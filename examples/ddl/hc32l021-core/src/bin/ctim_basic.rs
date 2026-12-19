//! CTIM0/1 的六路基本定时器依次驱动板载 LED 闪烁。
//!
//! HC32L021C8PB：PA12 低电平点亮，无需额外接线。
//! PCLK 为默认 4 MHz，DIV128、ARR=15624，溢出周期约 500 ms。
//! 六路轮流各等待一次溢出并翻转 LED；无需中断。
#![no_std]
#![no_main]

use cortex_m_rt::entry;
use hc32_ddl_hal::Config;
use hc32_ddl_hal::ctim::{BasicTimers, Channel, Instance};
use hc32_ddl_hal::gpio::{Drive, Level, Output};
use panic_halt as _;

fn wait_overflow<T: Instance>(timers: &mut BasicTimers<'_, T>, channel: Channel) {
    timers.configure(channel, 7, 15624, true);
    timers.start(channel);
    while !timers.is_overflow(channel) {}
    timers.clear_overflow(channel);
}

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(Config::default());
    let mut led = Output::new(p.PA12, Level::High, Drive::High);
    let mut ctim0 = BasicTimers::new(p.CTIM0);
    let mut ctim1 = BasicTimers::new(p.CTIM1);
    loop {
        for channel in [Channel::First, Channel::Second, Channel::Third] {
            wait_overflow(&mut ctim0, channel);
            led.toggle();
        }
        for channel in [Channel::First, Channel::Second, Channel::Third] {
            wait_overflow(&mut ctim1, channel);
            led.toggle();
        }
    }
}
