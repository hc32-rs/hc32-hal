//! LPUART1 轮询回环（调试器 CDC 串口版）：115200 / 9600 两档收发回显并断言。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：PA01（第 2 脚，LPUART1_TXD，
//! DS Rev1.20 表 3-2 端口复用表的 AF1）→ 调试器串口 RX；调试器串口 TX →
//! PA02（第 3 脚，LPUART1_RXD，同表 AF1）。本例程的「回环」由主机侧
//! 代理完成：收到什么字节就原样发回什么字节（主机侧脚本见本包 `uart_proxy.py`）。
//! PA02 的内部上拉由驱动默认打开（RM 15.4.2 步骤 1），主机不发送时
//! RXD 仍被上拉为高电平。
//!
//! 因回环对端是主机代理而非板上短接线，本例程做了两点适配：
//!
//! 1. 系统时钟配到 RC48M 48 MHz：PCLK = 4 MHz 时 115200 的量化误差
//!    达 −3.55 %（实际 111111），跨调试器 CDC 的两颗 UART（芯片按
//!    实际值发、主机按标称值采）帧尾会采错；48 MHz 下 115200 的
//!    `SCNT` = 104，实际 115384（+0.16 %），主机按实际值采样后误差
//!    可忽略。时钟切换本身（出厂校准字加载、`FLASH_CR.WAIT`）由
//!    `init` 按 `blinky_rc48m48` 同一路径完成。
//! 2. 两档波特率之间留 500 ms 间隙：主机代理需要时间把 CDC 串口从
//!    115384 切到 9600，芯片随后才会以新波特率发送下一段报文。
//!
//! 预期现象：LED（PA12，第 20 脚，低电平点亮）在测试期间点亮，
//! 全部断言通过后熄灭；任一断言失败时程序停机，LED 保持点亮。
//!
//! 覆盖的审阅清单条目：A1（轮询收发回环，115200 与 9600 两档）、
//! A5 的波特率部分、C17（48 MHz 下的最低可用波特率边界）。

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::{Peripherals, delay::Delay};

use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::lpuart::{Config, Lpuart, Lpuart1};
use hc32_ddl_hal::peripherals::{PA01, PA02};
use hc32_ddl_hal::{Config as HalConfig, clock, pac};

/// 回环测试用的报文。
const PATTERN: &[u8] = b"HC32L021 LPUART1 loopback\r\n";

/// PCLK = 48 MHz 下的最低可用波特率。
///
/// RM 15.3.4：波特率 = `f_SCLK / (OVER × SCNT)`，本驱动固定
/// `OVER = 4`（RM 15.5.3 编码 0b10），`SCNT` 为 16 位寄存器，
/// 取整规则为四舍五入（`compute_baud`）。184 baud →
/// `SCNT` = round(48e6/736) = 65217，可配；183 baud →
/// `SCNT` = round(48e6/732) = 65574 > 65535，溢出不可配。
const LOWEST_BAUD: u32 = 184;
/// 低一档的波特率：应当因 `SCNT` 溢出而构造失败。
const BELOW_LOWEST_BAUD: u32 = 183;
/// `LOWEST_BAUD` 的实际回读值：`baudrate()` 返回整数除法截断的
/// `48_000_000 / (4 × 65217)` = `48000000/260868`，商 184 余 288，
/// 即恰好 184。
const LOWEST_BAUD_ACTUAL: u32 = 184;

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(HalConfig {
        clock: Some(clock::Config {
            rc48m: clock::Rc48mFreq::Mhz48,
            ..Default::default()
        }),
    });
    debug_assert_eq!(clock::clocks().hclk.0, 48_000_000);
    // 只取 LED 引脚，其余单例（PA01/PA02/LPUART1 等）随 `..` 一并
    // 释放：下面要用不同波特率反复重建 LPUART1 实例，统一走
    // `steal()` 重新取得，保证任一时刻只有一个持有者。
    let hc32_ddl_hal::peripherals::Peripherals { PA12, .. } = p;
    let mut led = Output::new(PA12, Level::High, Drive::High);
    let mut delay = Delay::new(Peripherals::take().unwrap().SYST, clock::clocks().hclk.0);
    led.set_low();

    // C17：当前时钟（48 MHz）下的波特率下限边界。
    check_lowest_baudrate();

    // A1：115200 与 9600 两档轮询回环。
    echo_at(115_200);
    // 间隙：给主机代理留出切换 CDC 波特率的时间。
    delay.delay_ms(500);
    echo_at(9_600);

    // 全部通过：LED 熄灭。
    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}

/// 校验当前时钟下的最低可用波特率边界。
///
/// `Lpuart::new` 先算波特率再动硬件，配置失败不会留下副作用
/// （驱动文档），因此失败档可以直接丢弃。
fn check_lowest_baudrate() {
    let pclk = clock::clocks().pclk.0;
    assert_eq!(pclk, 48_000_000, "本例程应运行在 RC48M 48 MHz");

    // 低一档：SCNT = round(48e6 / (4 × 183)) = 65574 > 65535 → 构造失败。
    let too_low = Lpuart::new(
        unsafe { Lpuart1::steal() },
        unsafe { PA01::steal() },
        unsafe { PA02::steal() },
        Config {
            baudrate: BELOW_LOWEST_BAUD,
            ..Config::default()
        },
    );
    assert!(
        too_low.is_err(),
        "{BELOW_LOWEST_BAUD} baud 在 48 MHz 下应因 SCNT 溢出而构造失败"
    );

    // 最低可用档：SCNT = round(48e6 / (4 × 184)) = 65217 → 可配，
    // 实际波特率 = 48e6 / (4 × 65217) = 184（商 184 余 288，截断后仍为 184）。
    let lowest = Lpuart::new(
        unsafe { Lpuart1::steal() },
        unsafe { PA01::steal() },
        unsafe { PA02::steal() },
        Config {
            baudrate: LOWEST_BAUD,
            ..Config::default()
        },
    )
    .expect("最低可用波特率应能配置");
    assert_eq!(lowest.baudrate(), LOWEST_BAUD_ACTUAL);
}

/// 在指定波特率下做一次「发送 → 回读 → 逐字节比对」的回环。
///
/// 每次调用都重新构造 LPUART1 实例：波特率在 `SCON.OVER` 与
/// `SCNT` 里，只能在构造时确定。
fn echo_at(baudrate: u32) {
    // 上一个实例已随上一轮调用结束而释放，这里重新取得单例。
    // safety: 单线程例程，上一个实例已析构，同一单例没有第二个持有者。
    let mut uart = Lpuart::new(
        unsafe { Lpuart1::steal() },
        unsafe { PA01::steal() },
        unsafe { PA02::steal() },
        Config {
            baudrate,
            ..Config::default()
        },
    )
    .expect("LPUART1 应能配置该波特率");

    // 实际波特率与目标值的量化误差（RM 15.3.4：SCNT 只能取整数）。
    // 取整带来的相对误差上界是 1/(2×SCNT)：48 MHz 下 115200 的
    // SCNT = 104，量化误差 +0.16 %（实际 115384）；4 MHz 下 SCNT
    // 只剩 9，误差 −3.55 %（实际 111111），跨 CDC 收发就会帧尾采错。
    let actual = uart.baudrate();
    let scnt = pac::LPUART1.scnt().read().scnt() as i64;
    let rel = (actual as i64 - baudrate as i64).abs() * 10_000 / baudrate as i64;
    assert!(
        rel <= 10_000 / (2 * scnt) + 1,
        "波特率量化误差应不超过 1/(2×SCNT)，目标 {baudrate}，实际 {actual}，SCNT {scnt}"
    );

    // LPUART 的接收缓存只有一帧（RM 15.3.8：保持已收帧直到下一帧的
    // 停止位到达），所以必须「发一个、收一个」交替进行，不能先发完
    // 整段再回读。经调试器 CDC 转发时每字节约 1~3 ms 往返，阻塞读
    // 没有超时，任意延迟都能等。
    for &expected in PATTERN {
        uart.blocking_write(expected).expect("回环发送失败");
        let got = uart.blocking_read().expect("回环接收失败");
        assert_eq!(got, expected, "回显字节不一致");
    }
}
