//! ADC 外部通道单次转换：BGR 使能后循环读 AIN8（P02）单次转换结果，
//! 经 LED 短闪次数指示（0~4095 映射为 1~8 次短闪，无需串口读值）。
//!
//! 例程所需接线（HC32L110C6PA）：
//! - LED：P23，低电平点亮（输出 0 亮、1 灭）；
//! - 待测电压：0~VCC 接 P02（AIN8，配为模拟端口），例如电位器两端接
//!   VCC/GND、滑动端接 P02，或直接用跳线接 GND/VCC。
//!
//! 预期现象：每轮先短闪 N 次（120 ms 亮/灭）再熄灭 900 ms，N = 转换结果
//! 高 3 位 + 1——P02 接 GND 时 N=1，接 VCC 时 N=8，半压约 N=4/5。
//!
//! 说明：
//! - BGR 必须先使能（RM 24.1 注 3：使用 ADC 必须使能 BGR，AVCC 参考档
//!   亦然，驱动构造时断言）；BGR 稳定 20us（RM 24.1 注 2）与 30us
//!   （RM 22.6.1 注）两说，取保守值延时 30us。
//! - AIN8 无扫描使能位（CR2 只有 CH0EN~CH7EN），本例程走单次转换
//!   （RM 21.4），结果落在 ADC_result。
//! - 原始转换值经 `black_box` 保留，可用调试器观察（变量 `v`）。

#![no_std]
#![no_main]

use core::hint::black_box;

use cortex_m::{Peripherals, delay::Delay};
use cortex_m_rt::entry;
use panic_halt as _;

use hc32_ddl_hal::adc::{Adc, Channel, Config};
use hc32_ddl_hal::bgr::Bgr;
use hc32_ddl_hal::gpio::{Drive, Flex, Level, Output};
use hc32_ddl_hal::{Config as SysConfig, clock};

/// 失败指示：短闪 `n` 次后熄灭 900 ms，循环（LED 低电平点亮）。
fn fail(led: &mut Output, delay: &mut Delay, n: u32) -> ! {
    loop {
        for _ in 0..n {
            led.set_low();
            delay.delay_ms(120);
            led.set_high();
            delay.delay_ms(120);
        }
        delay.delay_ms(900);
    }
}

#[entry]
fn main() -> ! {
    // 保持复位默认时钟：RCH 4 MHz，HCLK = PCLK = 4 MHz。
    let p = hc32_ddl_hal::init(SysConfig::default());

    let mut delay = Delay::new(Peripherals::take().unwrap().SYST, clock::clocks().hclk.0);
    let mut led = Output::new(p.P23, Level::High, Drive::High);

    // BGR 使能并等待稳定（RM 24.1 注 2/注 3，取 30us 保守值）。
    let mut bgr = Bgr::new(p.BGR);
    bgr.enable();
    delay.delay_us(30);

    // P02 配置为模拟端口（RM 21.4 Step1），作为 AIN8 输入。
    let mut ain8 = Flex::new(p.P02);
    ain8.set_as_analog();

    // AVCC 参考、AdcClk = PCLK = 4 MHz、8 采样周期（RM 21.3 速度限内）。
    let mut adc = Adc::new(p.ADC, &bgr, Config::default());

    loop {
        // 单次转换，阻塞至 START 自清（RM 21.4 Step10/11）。
        let v = match adc.read(Channel::Ain8) {
            Some(v) => v,
            // 超时（START 未清零，如时钟源异常）：短闪 2 次指示。
            None => fail(&mut led, &mut delay, 2),
        };
        black_box(v);

        // 结果高 3 位 + 1 = 短闪次数：GND→1，VCC→8。
        let n = u32::from(v >> 9) + 1;
        for _ in 0..n {
            led.set_low();
            delay.delay_ms(120);
            led.set_high();
            delay.delay_ms(120);
        }
        delay.delay_ms(900);
    }
}
