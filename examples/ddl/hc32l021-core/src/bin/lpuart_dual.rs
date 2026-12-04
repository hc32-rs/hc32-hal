//! LPUART0 与 LPUART1 双实例并行：验证两路互不干扰。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：两根回环线：
//!
//! - PA11（第 16 脚，LPUART0_TXD，DS Rev1.20 表 3-2 的 AF5）→
//!   PA10（第 15 脚，LPUART0_RXD，同表 AF5）；
//! - PA01（第 2 脚，LPUART1_TXD，同表 AF1）→
//!   PA02（第 3 脚，LPUART1_RXD，同表 AF1）。
//!
//! 预期现象：LED（PA12，第 20 脚，低电平点亮）在测试期间点亮，
//! 全部断言通过后熄灭；任一断言失败时程序停机，LED 保持点亮。
//!
//! 覆盖的审阅清单条目：A6（双实例互不干扰）。
//!
//! 检查内容：
//!
//! - 两个实例的门控位都打开（`PERI_CLKEN0.LPUART0` / `.LPUART1`，
//!   RM 6.6.9）；
//! - 两路用不同波特率，`SCNT` 寄存器读回的值不同（RM 15.5.4），
//!   说明波特率发生器互相独立；
//! - 两路交替收发，各自的回环数据都正确，说明并行工作不串扰。

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::delay::Delay;

use hc32_ddl_hal::clock::{self, PeripheralGate};
use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::lpuart::{Config, Lpuart, Lpuart0, Lpuart1};
use hc32_ddl_hal::peripherals::{PA01, PA02, PA10, PA11};
use hc32_ddl_hal::{Config as HalConfig, pac};

/// LPUART0 的波特率。
const BAUDRATE0: u32 = 115_200;
/// LPUART1 的波特率（与 LPUART0 不同）。
const BAUDRATE1: u32 = 9_600;

/// 交替收发的轮数。
const ROUNDS: usize = 8;

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(HalConfig::default());
    // 只取 LED 引脚，其余单例随 `..` 释放；两个 LPUART 与引脚
    // 统一用 `steal()` 重新取得，保证任一时刻只有一个持有者。
    let hc32_ddl_hal::peripherals::Peripherals { PA12, .. } = p;
    let mut led = Output::new(PA12, Level::High, Drive::High);
    let cp = unsafe { cortex_m::Peripherals::steal() };
    let mut delay = Delay::new(cp.SYST, clock::clocks().hclk.0);
    led.set_low();

    // safety: 单线程例程，`init()` 发放的同名单例已随上面的解构释放。
    let mut uart0 = Lpuart::new(
        unsafe { Lpuart0::steal() },
        unsafe { PA11::steal() },
        unsafe { PA10::steal() },
        Config {
            baudrate: BAUDRATE0,
            ..Config::default()
        },
    )
    .expect("LPUART0 应能配置");
    let mut uart1 = Lpuart::new(
        unsafe { Lpuart1::steal() },
        unsafe { PA01::steal() },
        unsafe { PA02::steal() },
        Config {
            baudrate: BAUDRATE1,
            ..Config::default()
        },
    )
    .expect("LPUART1 应能配置");

    // 门控：两个实例的时钟都要打开。
    assert!(
        clock::is_peripheral_enabled(PeripheralGate::Lpuart0),
        "PERI_CLKEN0.LPUART0 应已使能"
    );
    assert!(
        clock::is_peripheral_enabled(PeripheralGate::Lpuart1),
        "PERI_CLKEN0.LPUART1 应已使能"
    );

    // 波特率发生器互相独立：两路的 SCNT 不同。
    let scnt0 = pac::LPUART0.scnt().read().scnt();
    let scnt1 = pac::LPUART1.scnt().read().scnt();
    assert_ne!(scnt0, scnt1, "两路波特率不同，SCNT 应不同");
    assert_eq!(uart0.baudrate(), BAUDRATE0);
    assert_eq!(uart1.baudrate(), BAUDRATE1);

    // 交替收发：两路各自回环，数据都应正确。
    for round in 0..ROUNDS {
        let byte0 = 0x30u8 + (round as u8);
        let byte1 = 0x70u8 + (round as u8);

        uart0.blocking_write(byte0).expect("LPUART0 发送失败");
        uart1.blocking_write(byte1).expect("LPUART1 发送失败");

        assert_eq!(
            uart0.blocking_read().expect("LPUART0 接收失败"),
            byte0,
            "LPUART0 回显不一致"
        );
        assert_eq!(
            uart1.blocking_read().expect("LPUART1 接收失败"),
            byte1,
            "LPUART1 回显不一致"
        );
    }

    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}
