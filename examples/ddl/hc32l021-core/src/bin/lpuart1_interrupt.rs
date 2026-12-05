//! LPUART1 中断收发（调试器 CDC 串口版）：验证 `on_rx_interrupt` /
//! `on_tx_interrupt` 互不误清。
//!
//! 例程所需接线与 `lpuart1_echo` 相同：PA01（第 2 脚，LPUART1_TXD）→
//! 调试器串口 RX；调试器串口 TX → PA02（第 3 脚，LPUART1_RXD）。
//! 回环由主机侧代理完成：收到什么字节就原样发回什么字节
//! （主机侧脚本见本包 `uart_proxy.py`）。
//!
//! 系统时钟配到 RC48M 48 MHz（理由见 `lpuart1_echo` 文档注释）。
//!
//! 因回环对端是主机代理，本例程为 CDC 往返延迟放宽两处时序：
//! `wait_frame` 取 50 ms（每字节经主机代理回环约 1~3 ms，USB 抖动
//! 再放宽一个量级），收齐 22 字节的等待上限取 500 ms。
//!
//! 例程分两段：
//!
//! 1. **寄存器级标志独立性**：让 `ISR.RC` 与 `ISR.TC` 同时置位，
//!    分别调用 `on_rx_interrupt()` 与 `on_tx_interrupt()`，断言
//!    「接收路径只清 RC/FE/PE、发送路径只清 TC」（RM 15.5.7：
//!    `ICR` 写 0 清除、写 1 无效）。
//! 2. **中断收发**：使能 `SCON.RCIE` 并放开 NVIC 的 LPUART1 向量，
//!    接收中断里读 `SBUF` 并计数/异或，主循环发送固定报文后核对
//!    收到的字节数与异或值；随后使能 `SCON.TCIE`，发送一帧并核对
//!    发送完成中断的计数。
//!
//! 覆盖的审阅清单条目：A2（中断收发、收发中断互不误清）。
//!
//! 注意：第 1 段刻意**直接写 `SBUF`** 发起发送，因为驱动的
//! `blocking_write` 会等 `TC` 并随即清掉它（RM 15.4.1 步骤 9~10），
//! 无法让 `RC` 与 `TC` 同时置位。

#![no_std]
#![no_main]

use core::sync::atomic::{AtomicU8, AtomicU32, Ordering};

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::delay::Delay;
use cortex_m::peripheral::NVIC;

use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::lpuart::{Config, Lpuart, Lpuart1};
use hc32_ddl_hal::peripherals::{PA01, PA02};
use hc32_ddl_hal::{Config as HalConfig, clock, pac};

/// 中断收到的字节数。
static RX_COUNT: AtomicU32 = AtomicU32::new(0);
/// 中断收到的字节异或值（用于逐字节核对内容）。
static RX_XOR: AtomicU8 = AtomicU8::new(0);
/// 发送完成中断（`TC`）被观察到的次数。
static TX_DONE: AtomicU32 = AtomicU32::new(0);
/// 帧错误次数。
static FE_COUNT: AtomicU32 = AtomicU32::new(0);
/// 奇偶校验错误次数。
static PE_COUNT: AtomicU32 = AtomicU32::new(0);

/// 中断收发的报文。
const PATTERN: &[u8] = b"HC32L021 LPUART1 IRQ\r\n";

/// 波特率。
const BAUDRATE: u32 = 115_200;

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(HalConfig {
        clock: Some(clock::Config {
            rc48m: clock::Rc48mFreq::Mhz48,
            ..Default::default()
        }),
    });
    debug_assert_eq!(clock::clocks().hclk.0, 48_000_000);
    // 只取 LED 引脚，其余单例随 `..` 释放；LPUART1 与 PA01/PA02
    // 统一用 `steal()` 重新取得，保证任一时刻只有一个持有者。
    let hc32_ddl_hal::peripherals::Peripherals { PA12, .. } = p;
    let mut led = Output::new(PA12, Level::High, Drive::High);

    let cp = unsafe { cortex_m::Peripherals::steal() };
    let mut delay = Delay::new(cp.SYST, clock::clocks().hclk.0);
    led.set_low();

    // safety: 单线程例程，`init()` 发放的同名单例已随上面的
    // 解构释放，此处重新取得后即为唯一持有者。
    let uart = Lpuart::new(
        unsafe { Lpuart1::steal() },
        unsafe { PA01::steal() },
        unsafe { PA02::steal() },
        Config {
            baudrate: BAUDRATE,
            ..Config::default()
        },
    )
    .expect("LPUART1 应能配置");
    let (mut tx, mut rx) = uart.split();

    // 第 1 段：接收路径与发送路径的清除位互不干扰。
    check_flag_independence(&mut delay);
    // 第 2 段：中断收发。
    check_interrupt_io(&mut tx, &mut rx, &mut delay);

    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}

/// 直接写 `SBUF` 发一个字节，不等待 `TC`。
///
/// 这样 `ISR.RC`（回显收到）与 `ISR.TC`（本帧发完）会同时置位，
/// 便于观察两个中断入口各自清除哪些标志。
fn send_without_waiting_tc(byte: u8) {
    while !pac::LPUART1.isr().read().txe() {}
    pac::LPUART1.sbuf().write(|w| {
        w.set_data(byte);
        w.set_data8(false);
    });
}

/// 等待一帧的回显经主机代理返回。
///
/// 板上短接回环时一帧只要 87 µs，本例程走调试器 CDC：主机收到
/// 字节再原样发回，单字节往返约 1~3 ms（USB 抖动可再放宽），取
/// 50 ms 足够容纳一个字节的往返。
fn wait_frame(delay: &mut Delay) {
    delay.delay_ms(50);
}

/// 第 1 段：验证 `on_rx_interrupt()` 与 `on_tx_interrupt()` 各自只清
/// 自己的标志位。
fn check_flag_independence(delay: &mut Delay) {
    // 第一帧：RC 与 TC 同时置位。
    send_without_waiting_tc(0x5A);
    wait_frame(delay);
    let isr = pac::LPUART1.isr().read();
    assert!(isr.rc(), "回显应已收到，ISR.RC 应置位");
    assert!(isr.tc(), "本帧应已发完，ISR.TC 应置位");

    // 接收路径：清 RC 与 FE/PE，不动 TC。
    // safety: 本文件只绑定一次 LPUART1 向量，驱动实例由主流程独占。
    let (byte, fe, pe) = unsafe { lpuart1_irq::on_rx_interrupt() };
    assert_eq!(byte, Some(0x5A), "接收路径应读出回显字节");
    assert!(!fe && !pe, "正常帧不应报帧错误/校验错误");
    let isr = pac::LPUART1.isr().read();
    assert!(!isr.rc(), "接收路径应清 RC");
    assert!(isr.tc(), "接收路径不应清 TC");

    // 第二帧：RC 再次置位（TC 仍为 1）。
    send_without_waiting_tc(0xA5);
    wait_frame(delay);
    let isr = pac::LPUART1.isr().read();
    assert!(isr.rc(), "第二帧回显应已收到");
    assert!(isr.tc(), "TC 应仍为 1");

    // 发送路径：清 TC，不动 RC。
    // safety: 同上。
    let done = unsafe { lpuart1_irq::on_tx_interrupt() };
    assert!(done, "发送路径应报告本帧已发完");
    let isr = pac::LPUART1.isr().read();
    assert!(!isr.tc(), "发送路径应清 TC");
    assert!(isr.rc(), "发送路径不应清 RC");

    // 收尾：把 RC 清掉。
    // safety: 同上。
    let (byte, _, _) = unsafe { lpuart1_irq::on_rx_interrupt() };
    assert_eq!(byte, Some(0xA5));
}

/// 第 2 段：中断收发。
fn check_interrupt_io(
    tx: &mut hc32_ddl_hal::lpuart::LpuartTx<'_, Lpuart1>,
    rx: &mut hc32_ddl_hal::lpuart::LpuartRx<'_, Lpuart1>,
    delay: &mut Delay,
) {
    // 接收中断。
    rx.enable_rx_interrupt();
    // safety: 向量已在 `lpuart1_irq` 模块里绑定好处理函数。
    unsafe { NVIC::unmask(pac::Interrupt::LPUART1) };

    for &byte in PATTERN {
        tx.blocking_write(byte).expect("中断测试发送失败");
    }

    // 等最后一个回显的接收中断跑完。板上短接回环时 100 ms 绰绰
    // 有余，经主机代理每字节约 1~3 ms，22 字节约 30~70 ms，取
    // 500 ms 覆盖 USB 抖动。
    let mut waited = 0u32;
    while RX_COUNT.load(Ordering::Relaxed) < PATTERN.len() as u32 && waited < 500 {
        delay.delay_ms(1);
        waited += 1;
    }
    assert_eq!(
        RX_COUNT.load(Ordering::Relaxed),
        PATTERN.len() as u32,
        "接收中断次数应与发送字节数一致"
    );
    let expect_xor = PATTERN.iter().fold(0u8, |acc, &b| acc ^ b);
    assert_eq!(
        RX_XOR.load(Ordering::Relaxed),
        expect_xor,
        "中断收到的字节内容应与发出的一致"
    );
    assert_eq!(FE_COUNT.load(Ordering::Relaxed), 0, "不应出现帧错误");
    assert_eq!(PE_COUNT.load(Ordering::Relaxed), 0, "不应出现校验错误");

    // 发送完成中断：驱动的 `blocking_write` 会清掉 TC，因此这里
    // 在使能 TCIE 之后自己写一次 SBUF，让硬件置 TC 并触发中断。
    tx.enable_tx_complete_interrupt();
    let before = TX_DONE.load(Ordering::Relaxed);
    send_without_waiting_tc(0x3C);
    let mut waited = 0u32;
    while TX_DONE.load(Ordering::Relaxed) == before && waited < 100 {
        delay.delay_ms(1);
        waited += 1;
    }
    assert_eq!(
        TX_DONE.load(Ordering::Relaxed),
        before + 1,
        "发送完成中断应被观察到一次"
    );

    // 收尾：关掉中断使能。
    rx.disable_rx_interrupt();
    tx.disable_tx_complete_interrupt();
    NVIC::mask(pac::Interrupt::LPUART1);
}

/// LPUART1 中断向量与驱动生成的处理骨架。
///
/// 驱动的 `bind_lpuart_v4_interrupt!` 生成的模块名取宏的第一个参数，
/// 且该模块在调用处可见性为私有。因此这里把宏与向量处理函数放在
/// 同一个模块里，并把模块名取为 `LPUART1_HANDLER` 以避开与
/// `#[interrupt] fn LPUART1` 的同名冲突（向量处理函数的名字必须与
/// PAC 的中断枚举变体一致）。
mod lpuart1_irq {
    use core::sync::atomic::Ordering;

    // 属性宏（宏命名空间）。
    use cortex_m_rt::interrupt;
    // PAC 导出的中断枚举别名（类型命名空间，PAC 里
    // `pub use Interrupt as interrupt`）：`#[interrupt]` 展开后用它
    // 核对向量确实存在。
    use hc32_ddl_hal::pac::interrupt;

    use hc32_ddl_hal::pac;

    hc32_ddl_hal::bind_lpuart_v4_interrupt!(LPUART1_HANDLER, Lpuart1);

    /// 转发驱动骨架的接收中断入口。
    ///
    /// 宏生成的模块在调用处可见性为私有，因此在这里包一层
    /// `pub` 转发函数，供主流程做标志独立性检查。
    ///
    /// # Safety
    ///
    /// 调用方须保证该向量未被并发处理（本文件只有一处绑定）。
    pub unsafe fn on_rx_interrupt() -> (Option<u8>, bool, bool) {
        unsafe { LPUART1_HANDLER::on_rx_interrupt() }
    }

    /// 转发驱动骨架的发送完成中断入口。
    ///
    /// # Safety
    ///
    /// 同 [`on_rx_interrupt`]。
    pub unsafe fn on_tx_interrupt() -> bool {
        unsafe { LPUART1_HANDLER::on_tx_interrupt() }
    }

    /// LPUART1 中断服务程序。
    ///
    /// 计数器只有本中断写、主循环读：thumbv6m 没有 CAS 原子指令，
    /// 这里用「读—改—写」两步，中间不会被本中断重入打断。
    #[interrupt]
    fn LPUART1() {
        let isr = pac::LPUART1.isr().read();
        if isr.rc() || isr.fe() || isr.pe() {
            // safety: 本文件是该向量的唯一处理函数，驱动实例由主流程独占。
            let (byte, fe, pe) = unsafe { LPUART1_HANDLER::on_rx_interrupt() };
            if fe {
                bump(&super::FE_COUNT);
            }
            if pe {
                bump(&super::PE_COUNT);
            }
            if let Some(byte) = byte {
                bump(&super::RX_COUNT);
                let xor = super::RX_XOR.load(Ordering::Relaxed);
                super::RX_XOR.store(xor ^ byte, Ordering::Relaxed);
            }
        }
        if isr.tc() {
            // safety: 同上。
            let done = unsafe { LPUART1_HANDLER::on_tx_interrupt() };
            if done {
                bump(&super::TX_DONE);
            }
        }
    }

    /// 计数器加一（只有中断写，主循环读）。
    fn bump(counter: &core::sync::atomic::AtomicU32) {
        let value = counter.load(Ordering::Relaxed);
        counter.store(value + 1, Ordering::Relaxed);
    }
}
