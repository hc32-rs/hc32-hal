//! VC0 电压比较：P 端接外部输入 PA00（VC0_INP0），N 端用 64 阶分压的
//! 1/2 AVCC 作参考，开数字滤波后轮询滤波输出电平驱动 LED。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：
//!
//! - LED：PA12（第 20 脚），低电平点亮；
//! - 比较输入：PA00（第 1 脚，VC0_INP0/VC0_INN0）接电位器滑动端
//!   （电位器两端接 AVCC/GND），或接 0.2 V~AVCC−0.2 V 之间的电压
//!   （VC 共模范围，DS 表 5-27；GND/AVCC 超出该范围，结果不保证）。
//!
//! 预期现象：PA00 电压高于约 1/2 AVCC 时 LED 亮，低于时灭（10mV 迟滞
//! 与数字滤波防抖，轮询周期 50 ms）。
//!
//! 说明（RM Rev1.20 第 19 章）：
//! - 分压器 Vref 固定为 AVCC，输出 = DIV/64 × AVCC（RM 19.4.2）；档位
//!   32 = 1/2 AVCC。DIV/DIVEN 由 VC0/VC1 共用。
//! - 低功耗偏置档只影响响应速度（RM 19.3.2），本系列没有 BGR。
//! - 数字滤波取 256 个 RC256K（约 256kHz）周期 ≈ 1 ms（RM 19.4.3）。
//! - 只用轮询输出（VCx_SR.FLTV，RM 19.4.5），不使能 NVIC；比较结果也
//!   可经 `enable_output_pin` 路由到 PA14（VC0_OUT）观察，PA14 与 SWCLK
//!   复用，需先调用 `clock::set_swd_pin_gpio(true)`。
//!
//! 板测状态：**未板测**。

#![no_std]
#![no_main]

use core::hint::black_box;

use cortex_m::{Peripherals, delay::Delay};
use cortex_m_rt::entry;
use panic_halt as _;

use hc32_ddl_hal::gpio::{Drive, Flex, Level, Output};
use hc32_ddl_hal::vc::{
    Bias, Channel as VcId, ChannelConfig, DividerConfig, FilterClock, FilterConfig, FilterMode,
    FilterTime, Hysteresis, InputN, InputP, InterruptMode, OutputRouting, Vc, VcPin,
};
use hc32_ddl_hal::{Config, clock};

#[entry]
fn main() -> ! {
    // 保持复位默认时钟：RC48M 4 MHz，HCLK = PCLK = 4 MHz。
    let p = hc32_ddl_hal::init(Config::default());
    let hc32_ddl_hal::peripherals::Peripherals {
        PA00, PA12, VC, ..
    } = p;

    let mut delay = Delay::new(Peripherals::take().unwrap().SYST, clock::clocks().hclk.0);
    let mut led = Output::new(PA12, Level::High, Drive::High);

    // PA00 配置为模拟端口（VC0 输入，PxADS = 1，RM 19.4.3/DS 引脚表）。
    assert_eq!(
        <hc32_ddl_hal::peripherals::PA00 as VcPin>::VC0,
        Some(0),
        "PA00 应为 VC0 通道 0"
    );
    assert_eq!(
        <hc32_ddl_hal::peripherals::PA00 as VcPin>::VC1,
        None,
        "PA00 不接入 VC1"
    );
    let mut vin0 = Flex::new(PA00);
    vin0.set_as_analog();

    // 64 阶分压：使能，档位 32 = 32/64 × AVCC = 1/2 AVCC（RM 19.4.2）。
    let mut vc = Vc::new(
        VC,
        DividerConfig {
            enable: true,
            level: 32,
        },
    );

    let mut ch0 = vc.channel(VcId::C0);
    ch0.configure(ChannelConfig {
        p_input: InputP::Ch0,
        n_input: InputN::Divider,
        bias: Bias::MediumLow,
        hysteresis: Hysteresis::Mv10,
        filter: Some(FilterConfig {
            time: FilterTime::Cycles256,
            clock: FilterClock::Rc256k,
            mode: FilterMode::Normal,
        }),
        interrupt: InterruptMode::default(),
        routing: OutputRouting::NONE,
    });
    ch0.enable();

    loop {
        // 滤波后输出电平：'+' 端高于 '-' 端为 true（RM 19.1/19.4.5）。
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
