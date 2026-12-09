//! 外部通道采样：PA03（AIN2）接电源轨，与内部通道联合核对电压换算。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：
//!
//! - PA03（第 5 脚，AIN2）短接到 AVCC/DVCC（第 9 脚）——把外部通道
//!   接到已知电平（电源轨）上做判定。若把 PA03 改接 GND（第 7 脚），
//!   读数应接近 0，但本例程的断言按接 AVCC 写；
//! - PA12（第 20 脚）接低电平点亮的 LED 作指示灯。
//!
//! 预期现象：LED 常亮表示测试进行中，全部断言通过后熄灭；任一断言
//! 失败时程序停机，LED 保持点亮。
//!
//! 检查内容（RM Rev1.20 第 18 章，DS Rev1.20 第 3/5 章）：
//!
//! - 外部通道引脚先经 `Flex::set_as_analog` 配成模拟端口（RM 18.4.1
//!   步骤 1，`PAADS`）；PA03 在 RM 18.5.3 `CH0MUX` 位表与 DS 3.2 引脚
//!   功能表中均为 AIN2（编码 2）；
//! - 一步式 `blocking_read`：三槽序列 [AIN2, VCAP, AVCC/3]，读数组
//!   下标即槽号（RM 18.3.3：启动后先转换最高号槽，槽 0 最后采样）；
//! - `avcc_millivolts` 反推 AVCC（DS 5.3.1 工作电压 1.8~5.5 V）后，
//!   按 `电压 = 码值 × AVCC ÷ 4095`（RM 18.2：输入范围 0~Vref）换算
//!   PA03 电压，接电源轨时应与 AVCC 相差 ≤100 mV；
//! - `blocking_read_channel` 复测 AIN2：与首次读数差 ≤40 码（DS 表
//!   5-25 总不可调整误差 ±11 LSB，再留采样噪声裕量）。
//!
//! 数值查看：三个 `Atomic` static（`AIN2_CODE` / `AIN2_MV` /
//! `AVCC_MV`）可用调试器经 SWD 读取。
//!
//! 板测状态：**未板测**，实测码值与换算电压待上板记录。

#![no_std]
#![no_main]

use core::sync::atomic::{AtomicU16, AtomicU32, Ordering};

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::{Peripherals, delay::Delay};

use hc32_ddl_hal::adc::{self, Adc, AinPin, Channel, Config as AdcConfig, Sequence};
use hc32_ddl_hal::gpio::{Drive, Flex, Level, Output};
use hc32_ddl_hal::{Hertz, clock};

/// PA03 首次读数（12 位码值，供 SWD 查看）。
#[unsafe(no_mangle)]
static AIN2_CODE: AtomicU16 = AtomicU16::new(0);
/// PA03 换算电压（mV，供 SWD 查看）。
#[unsafe(no_mangle)]
static AIN2_MV: AtomicU32 = AtomicU32::new(0);
/// 反推的 AVCC（mV，供 SWD 查看）。
#[unsafe(no_mangle)]
static AVCC_MV: AtomicU32 = AtomicU32::new(0);

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(hc32_ddl_hal::Config::default());
    let hc32_ddl_hal::peripherals::Peripherals {
        PA03, PA12, ADC, ..
    } = p;
    let mut led = Output::new(PA12, Level::High, Drive::High);
    let cp = unsafe { Peripherals::steal() };
    let mut delay = Delay::new(cp.SYST, clock::clocks().hclk.0);
    led.set_low();

    // RM 18.4.1 步骤 1：外部通道引脚配成模拟端口（PAADS = 1）。
    // PA03 ↔ AIN2：`AinPin::CHANNEL` 应与 RM 18.5.3 位表的编码 2 一致。
    assert_eq!(
        <hc32_ddl_hal::peripherals::PA03 as AinPin>::CHANNEL,
        2,
        "PA03 的 AinPin 通道号应为 AIN2（编码 2）"
    );
    let mut pa03 = Flex::new(PA03);
    pa03.set_as_analog();

    // 复位默认 4 MHz 不分频：ADC 时钟 4 MHz、采样速率 250 ksps，
    // 对所有供电档合法（见 adc_avcc 例程的说明）。
    let mut adc = Adc::new(ADC, AdcConfig::default()).expect("默认时钟与默认配置应能通过构造校验");
    assert_eq!(adc.clock(), Hertz::mhz(4), "ADC 时钟应为 PCLK 不分频");

    // 三槽序列 [AIN2, VCAP, AVCC/3]，一步配置 + 启动 + 等待 + 读取。
    let [ain2_code, vcap_code, avcc_div3_code] = adc
        .blocking_read(&Sequence::three(
            Channel::Ain2,
            Channel::Vcap,
            Channel::AvccDiv3,
        ))
        .expect("ADC 时钟正常运行时扫描应在超时内完成");
    AIN2_CODE.store(ain2_code, Ordering::Relaxed);

    // 反推 AVCC 并换算 PA03 电压：接电源轨时应与 AVCC 基本一致。
    let avcc_mv = adc::avcc_millivolts(vcap_code, avcc_div3_code)
        .expect("VCAP 读数为 0 时才返回 None，正常转换不应出现");
    AVCC_MV.store(avcc_mv, Ordering::Relaxed);
    assert!(
        (1800..=5500).contains(&avcc_mv),
        "反推的 AVCC {avcc_mv} mV 应在 DS 5.3.1 工作电压范围 1.8~5.5 V 内"
    );
    let ain2_mv = u32::from(ain2_code) * avcc_mv / 4095;
    AIN2_MV.store(ain2_mv, Ordering::Relaxed);
    let drop = avcc_mv.saturating_sub(ain2_mv);
    assert!(
        drop <= 100,
        "PA03 接电源轨时换算电压 {ain2_mv} mV 应接近 AVCC {avcc_mv} mV（差 ≤100 mV）"
    );
    assert!(
        ain2_code >= 4000,
        "PA03 接电源轨时读数 {ain2_code} 应接近满量程 4095"
    );

    // 单通道快捷接口复测：与首次读数差应 ≤40 码（TUE ±11 LSB + 噪声）。
    let repeat = adc
        .blocking_read_channel(Channel::Ain2)
        .expect("ADC 时钟正常运行时扫描应在超时内完成");
    let repeat_diff = (i32::from(ain2_code) - i32::from(repeat)).abs();
    assert!(
        repeat_diff <= 40,
        "两次读数 {ain2_code}/{repeat} 差应 ≤40 码"
    );

    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}
