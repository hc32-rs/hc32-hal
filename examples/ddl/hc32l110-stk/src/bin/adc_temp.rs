//! 内部温度传感器测温：BGR 与温度传感器使能后，ADC 选内部 2.5V 参考
//! 读温度通道单次转换，按 RM 21.9 公式与 flash 校准值换算环境温度，
//! 结果合理性经 LED 指示。
//!
//! 例程所需接线（HC32L110C6PA）：LED 接 P23，低电平点亮（输出 0 亮、
//! 输出 1 灭）。无需其他接线。
//!
//! 预期现象：
//! - 温度读数合理（换算值 -20~70 °C 内）：LED 约 1 Hz 闪烁（500 ms
//!   亮/灭）；
//! - flash 校准值读出为 0 或 0xFFFF（空白值，量产芯片不应出现）：短闪
//!   3 次循环；
//! - 换算温度越出 -20~70 °C：短闪 4 次循环；
//! - 单次转换超时：短闪 2 次循环。
//!
//! 说明：
//! - 内部 2.5V 参考要求 VCC ≥ 2.8V（RM 21.3），板子须按 3.3V 供电。
//! - 温度通道要求 BUFEN = 1（RM 21.10.1 SEL 注）且 BGR 温度传感器使能
//!   （BGR_CR.TS_EN，RM 21.9 Step1 置 BGR_EN+TS_EN）；BGR/TS 稳定按
//!   保守值共等待 30us（RM 24.1 注 2 为 20us，TS 本身约 20us，RM 24.1
//!   TS_EN 注）。
//! - 校准值精度 ±5°C（RM 21.9），换算值仅供环境温度量级参考。
//! - 原始 AdcValue、Trim 与换算结果经 `black_box` 保留，可用调试器观察。

#![no_std]
#![no_main]

use core::hint::black_box;

use cortex_m::{Peripherals, delay::Delay};
use cortex_m_rt::entry;
use panic_halt as _;

use hc32_ddl_hal::adc::{self, Adc, Channel, Config, Reference, TS_TRIM_2V5_ADDR};
use hc32_ddl_hal::bgr::Bgr;
use hc32_ddl_hal::gpio::{Drive, Level, Output};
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

    // BGR 与温度传感器一并使能（RM 21.9 Step1），等待稳定（保守 30us）。
    let mut bgr = Bgr::new(p.BGR);
    bgr.enable_temperature_sensor();
    delay.delay_us(30);

    // 内部 2.5V 参考 + 输入放大器（温度通道要求 BUFEN=1，RM 21.10.1）。
    let mut adc = Adc::new(
        p.ADC,
        &bgr,
        Config {
            reference: Reference::Internal2V5,
            clock_div: adc::ClockDiv::Div1,
            sample_time: adc::SampleTime::Cycles8,
            input_buffer: true,
        },
    );

    // RM 21.9：内部 2.5V 参考的 16 位校准值存放地址。
    let trim = unsafe { core::ptr::read_volatile(TS_TRIM_2V5_ADDR as *const u16) };
    black_box(trim);
    if trim == 0 || trim == 0xFFFF {
        fail(&mut led, &mut delay, 3);
    }

    loop {
        let v = match adc.read(Channel::TempSensor) {
            Some(v) => v,
            None => fail(&mut led, &mut delay, 2),
        };
        // RM 21.9：temp = 25 + 0.0839 × Vref × (AdcValue − Trim)。
        let t = adc::temperature_millicelsius(v, trim, 2500);
        black_box(t);

        if !(-20_000..=70_000).contains(&t) {
            fail(&mut led, &mut delay, 4);
        }

        // 合理：约 1 Hz 闪烁。
        led.set_low();
        delay.delay_ms(500);
        led.set_high();
        delay.delay_ms(500);
    }
}
