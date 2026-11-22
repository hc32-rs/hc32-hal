//! VC0 电压比较：P 端接外部输入 VCIN1（P25），N 端用 64 阶分压的
//! 1/2 VCC 作参考，开 450us 数字滤波后轮询滤波后输出电平驱动 LED。
//!
//! 例程所需接线（HC32L110C6PA）：
//! - LED：P23，低电平点亮（输出 0 亮、1 灭）；
//! - 比较输入：电位器两端接 VCC/GND、滑动端接 P25（VCIN1，配为模拟
//!   端口），或跳线直接把 P25 接 GND / VCC。
//!
//! 预期现象：P25 电压高于约 1/2 VCC 时 LED 亮，低于约 1/2 VCC 时 LED
//! 灭（含迟滞边界外的滤波防抖，轮询周期 50 ms）。
//!
//! 说明：
//! - 分压 N 端取 VCC 参考（RM 22.6.1 REF2P5_SEL=0），分压来源 1.8V 以上
//!   满足 RM 22.1 要求；档位 31 = 32/64 × Vref = 1/2 VCC。
//! - 偏置选 1.2uA 档（RM 22.6.1 BIAS_SEL=01）：不依赖 BGR、无 VCC ≥ 2.8V
//!   限制（10uA/20uA 档才有，RM 22.6.1 注）；建立时间典型 5us（DS 7.3.15），
//!   450us 数字滤波（RM 22.6.2，FLTEN=1 才生效）之后远大于它。
//! - 本例程只用轮询输出（VC_IFR.VC0_Filter，RM 22.6.6），不使能 NVIC；
//!   滤波后输出电平亦可用 `enable_output_pin` 路由到 P03/P31 示波器观察。
//! - 比较结果经 `black_box` 保留，可用调试器观察（变量 `high`）。

#![no_std]
#![no_main]

use core::hint::black_box;

use cortex_m::{Peripherals, delay::Delay};
use cortex_m_rt::entry;
use panic_halt as _;

use hc32_ddl_hal::gpio::{Drive, Flex, Level, Output};
use hc32_ddl_hal::vc::{
    Bias, Channel as VcId, ChannelConfig, DividerConfig, DividerReference, FilterTime, Hysteresis,
    InputN, InputP, InterruptMode, OutputRouting, Vc,
};
use hc32_ddl_hal::{Config, clock};

#[entry]
fn main() -> ! {
    // 保持复位默认时钟：RCH 4 MHz，HCLK = PCLK = 4 MHz。
    let p = hc32_ddl_hal::init(Config::default());

    let mut delay = Delay::new(Peripherals::take().unwrap().SYST, clock::clocks().hclk.0);
    let mut led = Output::new(p.P23, Level::High, Drive::High);

    // P25 配置为模拟端口（VCIN1 输入，PxADS = 1，RM 表 6-2 模拟列）。
    let mut vin1 = Flex::new(p.P25);
    vin1.set_as_analog();

    // 64 阶分压：使能、档位 31 = 32/64 × VCC = 1/2 VCC，参考取 VCC。
    let mut vc = Vc::new(
        p.VC,
        DividerConfig {
            enable: true,
            level: 31,
            reference: DividerReference::Vcc,
        },
    );

    let mut ch0 = vc.channel(VcId::C0);
    ch0.configure(ChannelConfig {
        p_input: InputP::Ch1,
        n_input: InputN::DivOut,
        bias: Bias::N1u2,
        hysteresis: Hysteresis::None,
        filter: Some(FilterTime::Us450),
        interrupt: InterruptMode::default(),
        routing: OutputRouting::NONE,
    });
    ch0.enable();

    loop {
        // 滤波后输出电平：'+' 端高于 '-' 端为 true（RM 22.1/22.6.6）。
        let high = ch0.output();
        black_box(high);
        if high {
            led.set_low();
        } else {
            led.set_high();
        }
        delay.delay_ms(50);
    }
}
