//! ATIM3 模式 0 重载定时驱动板载 LED 闪烁。
//!
//! HC32L021C8PB：PA12 低电平点亮，无需额外接线。
//! 默认 PCLK 4 MHz，DIV64、重载值 34286，溢出周期约 500 ms。
//! 轮询每次溢出并翻转 LED，无需中断。
#![no_std]
#![no_main]

use cortex_m_rt::entry;
use hc32_ddl_hal::Config;
use hc32_ddl_hal::atim::{Prescaler, Timer};
use hc32_ddl_hal::gpio::{Drive, Level, Output};
use panic_halt as _;

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(Config::default());
    let mut led = Output::new(p.PA12, Level::High, Drive::High);
    let mut timer = Timer::new_reload(p.ATIM3, Prescaler::Div64, 34286);
    timer.start();
    loop {
        while !timer.is_overflow() {}
        timer.clear_overflow();
        led.toggle();
    }
}
