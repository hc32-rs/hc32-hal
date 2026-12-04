//! LED 闪烁：验证时钟树切换（RC48M 4 MHz → 48 MHz）与 GPIO 输出。
//!
//! 例程所需接线与 `blinky` 相同（HC32L021C8PB，PA12 接低电平点亮的
//! LED）。
//!
//! 预期现象：LED 同样以约 1 Hz（500 ms 亮、500 ms 灭）闪烁。
//!
//! 与 `blinky` 的区别：`hc32_ddl_hal::init` 传入时钟配置，把 RC48M 从
//! 复位默认的 4 MHz 切到 48 MHz 档（`RC48M_CR` 整字加载 0x0010_07B0 的
//! 出厂校准字，RM 6.2.2.2），并按 RM 4.2.2 把 `FLASH_CR.WAIT` 置 1
//! （HCLK > 24 MHz）。延时按切换后的 HCLK 计算，因此闪烁周期仍应为
//! 约 1 Hz；若时钟切换未生效（仍为 4 MHz）而延时按 48 MHz 计，LED 会
//! 慢约 12 倍（每段约 6 s），一眼可辨。

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::{Peripherals, delay::Delay};

use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::{Config, Hertz, clock};

/// 配置后的 HCLK 频率：RC48M 48 MHz、不分频。
const HCLK: Hertz = Hertz::mhz(48);

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(Config {
        clock: Some(clock::Config {
            rc48m: clock::Rc48mFreq::Mhz48,
            ..Default::default()
        }),
    });
    debug_assert_eq!(clock::clocks().hclk, HCLK);

    let mut delay = Delay::new(Peripherals::take().unwrap().SYST, clock::clocks().hclk.0);
    // 低电平点亮：初始输出高电平 = LED 熄灭。
    let mut led = Output::new(p.PA12, Level::High, Drive::High);

    loop {
        delay.delay_ms(500);
        led.toggle();
    }
}
