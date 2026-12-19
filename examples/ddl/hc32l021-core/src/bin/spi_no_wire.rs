//! 无需外部接线：完成一次 SPI 传输并以 LED 显示驱动状态。
//! MISO 未接时收到的数据不确定；本例不验证数据通信。
#![no_std]
#![no_main]

use cortex_m_rt::entry;
use embedded_hal::spi::SpiBus;
use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::spi::{Config, Spi};
use panic_halt as _;

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(Default::default());
    let mut led = Output::new(p.PA12, Level::Low, Drive::High);
    let mut spi = Spi::new(p.SPI, p.PA03, p.PA02, p.PA01, Config::default()).unwrap();
    spi.write(&[0xa5, 0x5a]).unwrap();
    spi.flush().unwrap();
    led.set_high();
    loop {
        cortex_m::asm::nop();
    }
}
