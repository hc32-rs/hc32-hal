//! PA02（MOSI）短接 PA01（MISO），PA03 输出 SCK。
//! 回环通过后 PA12 LED 熄灭；失败时保持点亮。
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
    let mut data = [0x00, 0xff, 0xa5, 0x5a, 0x81];
    let expected = data;
    spi.transfer_in_place(&mut data).unwrap();
    spi.flush().unwrap();
    assert_eq!(data, expected);
    led.set_high();
    loop {
        cortex_m::asm::nop();
    }
}
