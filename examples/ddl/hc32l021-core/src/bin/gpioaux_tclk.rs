//! PA14 输出 HCLK/8，供示波器或频率计测量。
//! 默认 HCLK 为 4 MHz，预期输出约 500 kHz。
//! PA14 与 SWCLK 共用，切换后调试器断开，重新连接需在复位时接管。
#![no_std]
#![no_main]

use cortex_m_rt::entry;
use hc32_ddl_hal::gpioaux::{Gpioaux, TclkDivider, TclkSource};
use panic_halt as _;

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(Default::default());
    let mut aux = Gpioaux::new(p.GPIOAUX);
    hc32_ddl_hal::clock::set_swd_pin_gpio(true);
    let _output = aux.tclk_output(p.PA14, TclkSource::Hclk, TclkDivider::Div8);
    loop {
        cortex_m::asm::nop();
    }
}
