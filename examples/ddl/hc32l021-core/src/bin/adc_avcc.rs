//! 测量供电电压：内部通道 VCAP + AVCC/3 反推 AVCC（无需外部接线）。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：**无需任何外部接线**。
//! VCAP（内核 LDO 输出）与 AVCC/3（片内 1/3 分压）都是 ADC 内部通道
//! （DS Rev1.20 表 3-3，RM Rev1.20 18.5.3 的编码 8/9），不占引脚。
//! PA12（第 20 脚）接低电平点亮的 LED 作指示灯。
//!
//! 预期现象：LED 常亮表示测试进行中，全部断言通过后熄灭；任一断言
//! 失败时程序停机，LED 保持点亮。
//!
//! 检查内容（RM Rev1.20 第 18 章，DS Rev1.20 第 5 章）：
//!
//! - RM 18.4.1 步骤 7~11 的手工流程：`configure_sequence` → `start`
//!   （先清 `SQRIF` 再写 `START = 1`）→ `wait_complete`（带超时轮询
//!   `IFR.SQRIF`）→ `read_results`；
//! - AVCC/3 读数应接近 4095/3 = 1365：分压比固定 1/3，读数不随 AVCC
//!   绝对值变化（DS 表 5-25 `DEV_AVCC/3` 精度 ±3%、总误差 ±11 LSB），
//!   允许 ±150 码；
//! - `avcc_millivolts` 用厂商例程 `adc_scan_sqr_avcc` 的同一条公式
//!   `AVCC = VCAP × (AVCC/3 读数 ÷ VCAP 读数) × 3` 反推 AVCC，应落在
//!   DS 5.3.1 的工作电压范围 1.8~5.5 V；
//! - VCAP 通道读数与反推结果交叉核对：理论读数为
//!   `4095 × VCAP ÷ AVCC`（VCAP 标称 1.6 V，DS 表 5-4 容差 ±5%），
//!   允许 ±10%；
//! - `clock()` / `sample_rate()`：复位默认 RC48M 4 MHz 不分频，ADC
//!   时钟 = PCLK = 4 MHz（RM 18.5.2 `CLKDIV`），采样速率 = 时钟 ÷
//!   （采样周期 + 12）= 250 ksps（RM 18.3.2）。
//!
//! 数值查看：三个 `Atomic` static（`VCAP_CODE` / `AVCC_DIV3_CODE` /
//! `AVCC_MV`）可用调试器经 SWD 读取。
//!
//! 板测状态：**未板测**，实测 AVCC 毫伏值与两路码值待上板记录。

#![no_std]
#![no_main]

use core::sync::atomic::{AtomicU16, AtomicU32, Ordering};

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::{Peripherals, delay::Delay};

use hc32_ddl_hal::adc::{self, Adc, Channel, Config as AdcConfig, Sequence};
use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::{Hertz, clock};

/// VCAP 通道读数（12 位码值，供 SWD 查看）。
#[unsafe(no_mangle)]
static VCAP_CODE: AtomicU16 = AtomicU16::new(0);
/// AVCC/3 通道读数（12 位码值，供 SWD 查看）。
#[unsafe(no_mangle)]
static AVCC_DIV3_CODE: AtomicU16 = AtomicU16::new(0);
/// 反推的 AVCC（mV，供 SWD 查看）。
#[unsafe(no_mangle)]
static AVCC_MV: AtomicU32 = AtomicU32::new(0);

/// AVCC/3 的理论码值：12 位满量程 4095 对应 Vref = AVCC，
/// 输入 AVCC/3 即 4095/3。
const AVCC_DIV3_NOMINAL: u32 = 4095 / 3;

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(hc32_ddl_hal::Config::default());
    let hc32_ddl_hal::peripherals::Peripherals { PA12, ADC, .. } = p;
    let mut led = Output::new(PA12, Level::High, Drive::High);
    let cp = unsafe { Peripherals::steal() };
    let mut delay = Delay::new(cp.SYST, clock::clocks().hclk.0);
    led.set_low();

    // 复位默认时钟：RC48M 4 MHz 不分频，ADC 时钟 = PCLK = 4 MHz，
    // 对 DS 表 5-25 的所有供电档都合法（1.8~2.4 V 档上限恰为 4 MHz，
    // 采样周期 4 → 16 个 ADCCLK = 250 ksps，恰为该档采样率上限）。
    let adc_config = AdcConfig::default();
    let mut adc = Adc::new(ADC, adc_config).expect("默认时钟与默认配置应能通过构造校验");
    assert_eq!(
        adc.clock(),
        Hertz::mhz(4),
        "复位默认 4 MHz 不分频时 ADC 时钟应为 4 MHz"
    );
    assert_eq!(
        adc.sample_rate(),
        Hertz::khz(250),
        "采样速率应为 ADC 时钟 ÷（采样周期 + 12）= 4 MHz ÷ 16"
    );

    // RM 18.4.1 步骤 7~11：两槽序列 [VCAP, AVCC/3]，先配置序列，
    // start() 内部先清完成标志（步骤 9）再写 START = 1（步骤 10），
    // 阻塞等待 IFR.SQRIF（步骤 11）后按槽号读取 SQRRESULTx。
    adc.configure_sequence(&Sequence::two(Channel::Vcap, Channel::AvccDiv3));
    adc.start();
    adc.wait_complete()
        .expect("ADC 时钟正常运行时扫描应在超时内完成");
    let [vcap_code, avcc_div3_code] = adc.read_results();
    VCAP_CODE.store(vcap_code, Ordering::Relaxed);
    AVCC_DIV3_CODE.store(avcc_div3_code, Ordering::Relaxed);

    // AVCC/3 读数 ≈ 4095/3 = 1365，允许 ±3% 分压精度 + ±11 LSB 总误差
    // 再留裕量（DS 表 5-25）。
    let nominal = AVCC_DIV3_NOMINAL;
    assert!(
        (avcc_div3_code as i32 - nominal as i32).abs() <= 150,
        "AVCC/3 读数 {avcc_div3_code} 应接近理论值 {nominal}（分压比固定 1/3）"
    );

    // 与厂商例程 adc_scan_sqr_avcc 同一条公式反推 AVCC（mV），
    // 应落在 DS 5.3.1 的工作电压范围 1.8~5.5 V。
    let avcc_mv = adc::avcc_millivolts(vcap_code, avcc_div3_code)
        .expect("VCAP 读数为 0 时才返回 None，正常转换不应出现");
    AVCC_MV.store(avcc_mv, Ordering::Relaxed);
    assert!(
        (1800..=5500).contains(&avcc_mv),
        "反推的 AVCC {avcc_mv} mV 应在 DS 5.3.1 工作电压范围 1.8~5.5 V 内"
    );

    // 交叉核对：VCAP 读数理论值 = 4095 × VCAP ÷ AVCC（VCAP ±5% 容差，
    // 加总误差按 ±10% 判）。
    let vcap_theory = 4095u64 * u64::from(adc::VCAP_MV) / u64::from(avcc_mv);
    let vcap_diff = (i64::from(vcap_code) - i64::try_from(vcap_theory).unwrap_or(i64::MAX)).abs();
    assert!(
        vcap_diff * 10 <= vcap_theory as i64,
        "VCAP 读数 {vcap_code} 与理论值 {vcap_theory}（4095×VCAP/AVCC）偏差应 ≤10%"
    );

    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}
