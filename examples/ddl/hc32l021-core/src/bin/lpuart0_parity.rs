//! LPUART 奇偶校验：Mode3 + `B8CONT` 偶/奇，验证 `ISR.PE` 与 `Err(Parity)`。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：两个 LPUART 实例交叉连接，
//! 两根线都要接：
//!
//! - PA11（第 16 脚，LPUART0_TXD，DS Rev1.20 表 3-2 的 AF5）→
//!   PA02（第 3 脚，LPUART1_RXD，同表 AF1）；
//! - PA01（第 2 脚，LPUART1_TXD，同表 AF1）→
//!   PA10（第 15 脚，LPUART0_RXD，同表 AF5）。
//!
//! 预期现象：LED（PA12，第 20 脚，低电平点亮）在测试期间点亮，
//! 全部断言通过后熄灭；任一断言失败时程序停机，LED 保持点亮。
//!
//! 校验方式怎么制造错误：Mode3 的帧是「起始位 + 8 位数据 + 1 位
//! 硬件校验位 + 停止位」（RM 15.3.3.4），第 9 位由硬件按 `B8CONT`
//! 计算（RM 表 15-2）。让收发两端的校验方式不同（一边偶、一边奇），
//! 同一份数据在接收端就算不出正确的校验位，`ISR.PE` 置位、阻塞读
//! 返回 `Err(Parity)`。
//!
//! 覆盖的审阅清单条目：A4（奇偶校验与 `Err(Parity)`）。

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::delay::Delay;

use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::lpuart::{Config, Error, Lpuart, Lpuart0, Lpuart1, Parity};
use hc32_ddl_hal::peripherals::{PA01, PA02, PA10, PA11};
use hc32_ddl_hal::{Config as HalConfig, clock, pac};

/// 波特率。
const BAUDRATE: u32 = 115_200;

/// 测试用数据：0x00 的 8 个数据位全为 0，偶校验位为 0、奇校验位为 1。
const DATA: u8 = 0x00;

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(HalConfig::default());
    // 只取 LED 引脚，其余单例随 `..` 释放；LPUART0/LPUART1 与引脚
    // 统一用 `steal()` 重新取得，保证任一时刻只有一个持有者。
    let hc32_ddl_hal::peripherals::Peripherals { PA12, .. } = p;
    let mut led = Output::new(PA12, Level::High, Drive::High);
    let cp = unsafe { cortex_m::Peripherals::steal() };
    let mut delay = Delay::new(cp.SYST, clock::clocks().hclk.0);
    led.set_low();

    // 两端校验方式相同 → 传输正常。
    check_transfer(Parity::Even, Parity::Even, false, false, &mut delay);
    check_transfer(Parity::Odd, Parity::Odd, false, false, &mut delay);
    // 两端校验方式不同 → 接收端报校验错误。
    check_transfer(Parity::Even, Parity::Odd, false, true, &mut delay);
    check_transfer(Parity::Odd, Parity::Even, true, false, &mut delay);

    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}

/// 新建 LPUART0（TX = PA11，RX = PA10）。
fn new_lpuart0(parity: Parity) -> Lpuart<'static, Lpuart0> {
    // safety: 单线程例程，上一个实例已析构，同名单例没有第二个持有者。
    Lpuart::new(
        unsafe { Lpuart0::steal() },
        unsafe { PA11::steal() },
        unsafe { PA10::steal() },
        Config {
            baudrate: BAUDRATE,
            parity,
            ..Config::default()
        },
    )
    .expect("LPUART0 应能配置")
}

/// 新建 LPUART1（TX = PA01，RX = PA02）。
fn new_lpuart1(parity: Parity) -> Lpuart<'static, Lpuart1> {
    // safety: 同上。
    Lpuart::new(
        unsafe { Lpuart1::steal() },
        unsafe { PA01::steal() },
        unsafe { PA02::steal() },
        Config {
            baudrate: BAUDRATE,
            parity,
            ..Config::default()
        },
    )
    .expect("LPUART1 应能配置")
}

/// 等某个 LPUART 的接收完成标志置位。
fn wait_rc(regs: &pac::lpuart_ddl_v4::Lpuart, delay: &mut Delay) {
    let mut waited = 0u32;
    while !regs.isr().read().rc() {
        delay.delay_ms(1);
        waited += 1;
        assert!(waited < 100, "100 ms 内未收到数据");
    }
}

/// 跑一组校验方式组合。
///
/// `expect_error_at0` / `expect_error_at1` 指明 LPUART0 / LPUART1
/// 这一侧是否应当报校验错误。
fn check_transfer(
    parity0: Parity,
    parity1: Parity,
    expect_error_at0: bool,
    expect_error_at1: bool,
    delay: &mut Delay,
) {
    let mut uart0 = new_lpuart0(parity0);
    let mut uart1 = new_lpuart1(parity1);

    // LPUART0 → LPUART1。
    uart0.blocking_write(DATA).expect("LPUART0 发送失败");
    wait_rc(&pac::LPUART1, delay);
    if expect_error_at1 {
        assert!(
            pac::LPUART1.isr().read().pe(),
            "校验方式不同时 ISR.PE 应置位"
        );
        assert_eq!(
            uart1.blocking_read(),
            Err(Error::Parity),
            "校验方式不同时阻塞读应返回 Err(Parity)"
        );
        assert!(!pac::LPUART1.isr().read().pe(), "读完后 ISR.PE 应被清除");
    } else {
        assert_eq!(uart1.blocking_read().expect("LPUART1 接收失败"), DATA);
    }

    // LPUART1 → LPUART0。
    uart1.blocking_write(DATA).expect("LPUART1 发送失败");
    wait_rc(&pac::LPUART0, delay);
    if expect_error_at0 {
        assert!(
            pac::LPUART0.isr().read().pe(),
            "校验方式不同时 ISR.PE 应置位"
        );
        assert_eq!(
            uart0.blocking_read(),
            Err(Error::Parity),
            "校验方式不同时阻塞读应返回 Err(Parity)"
        );
        assert!(!pac::LPUART0.isr().read().pe(), "读完后 ISR.PE 应被清除");
    } else {
        assert_eq!(uart0.blocking_read().expect("LPUART0 接收失败"), DATA);
    }
}
