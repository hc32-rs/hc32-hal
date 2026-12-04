//! LED 闪烁：验证 GPIO 推挽输出与电平翻转（保持复位默认时钟）。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：PA12（第 20 脚）接低电平
//! 点亮的 LED，即 LED 阳极接 VCC、阴极经限流电阻接 PA12（输出 0 亮、
//! 输出 1 灭）。
//!
//! 预期现象：LED 以约 1 Hz（500 ms 亮、500 ms 灭）闪烁。
//!
//! 本例程不配置时钟树，`hc32_ddl_hal::init` 走默认路径：装载 RC48M
//! 4 MHz 出厂校准字，系统时钟保持复位默认 RC48M 4 MHz、不分频
//! （RM 6.6.2 SYSCTRL0 复位值 0x0000_8001）。需要验证时钟树切换时用
//! `blinky_rc48m48`。

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::{Peripherals, delay::Delay};

use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::{Config, Hertz, clock};

/// 当前 HCLK 频率：复位默认 RC48M 4 MHz、不分频。
const HCLK: Hertz = Hertz::mhz(4);

#[entry]
fn main() -> ! {
    // 保持复位默认时钟：RC48M 4 MHz，HCLK = 4 MHz（本系列没有 PCLK 分频，
    // 外设时钟等于 HCLK）。
    let p = hc32_ddl_hal::init(Config::default());
    debug_assert_eq!(clock::clocks().hclk, HCLK);

    let mut delay = Delay::new(Peripherals::take().unwrap().SYST, clock::clocks().hclk.0);
    // 低电平点亮：初始输出高电平 = LED 熄灭，避免上电瞬间误亮。
    let mut led = Output::new(p.PA12, Level::High, Drive::High);

    loop {
        delay.delay_ms(500);
        led.toggle();
    }
}
