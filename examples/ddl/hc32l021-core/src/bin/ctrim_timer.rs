//! CTRIM 周期定时驱动板载 LED 闪烁。
//!
//! HC32L021C8PB：PA12 低电平点亮，无需额外接线。
//! PCLK 为默认 4 MHz，DIV128、ARR=15624，稳态下溢周期约 500 ms。
//! 每次下溢翻转 LED，定时器持续运行；无需中断。
#![no_std]
#![no_main]

use cortex_m_rt::entry;
use hc32_ddl_hal::Config;
use hc32_ddl_hal::ctrim::{ClockSource, LowPowerTimer};
use hc32_ddl_hal::gpio::{Drive, Level, Output};
use panic_halt as _;

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(Config::default());
    let mut led = Output::new(p.PA12, Level::High, Drive::High);
    let mut timer = LowPowerTimer::new(p.CTRIM, ClockSource::Pclk, 7, 15624);
    timer.start();
    loop {
        while !timer.is_underflow() {}
        timer.clear_underflow();
        led.toggle();
    }
}
