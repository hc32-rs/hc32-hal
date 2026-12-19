//! GTIM0/1 轮流定时，驱动板载 LED 闪烁。
//!
//! HC32L021C8PB：PA12 低电平点亮，无需额外接线。
//! PCLK 为默认 4 MHz，DIV128、ARR=15624，溢出周期约 500 ms。
//! 每次溢出翻转 LED，GTIM0 和 GTIM1 交替工作。
#![no_std]
#![no_main]

use cortex_m_rt::entry;
use hc32_ddl_hal::Config;
use hc32_ddl_hal::ctim::{GeneralTimer, Instance};
use hc32_ddl_hal::gpio::{Drive, Level, Output};
use panic_halt as _;

fn wait_overflow<T: Instance>(timer: &mut GeneralTimer<'_, T>) {
    timer.configure(7, 15624, true);
    timer.start();
    while !timer.is_overflow() {}
    timer.clear_overflow();
}

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(Config::default());
    let mut led = Output::new(p.PA12, Level::High, Drive::High);
    let mut gtim0 = GeneralTimer::new(p.CTIM0);
    let mut gtim1 = GeneralTimer::new(p.CTIM1);
    loop {
        wait_overflow(&mut gtim0);
        led.toggle();
        wait_overflow(&mut gtim1);
        led.toggle();
    }
}
