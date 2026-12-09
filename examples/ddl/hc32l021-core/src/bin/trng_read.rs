//! TRNG 真随机数：连续生成多组 64 位随机数并做基本健全性检查
//! （无需外部接线）。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：**无需外部接线**（PA12 LED
//! 为板上固定接线）。
//! PA12（第 20 脚）接低电平点亮的 LED 作指示灯。
//!
//! 预期现象：LED 常亮表示测试进行中，全部断言通过后熄灭并停机；任一
//! 断言失败时 panic-halt，LED 保持点亮。
//!
//! 检查内容（RM Rev1.20 第 21 章）：
//!
//! - [`Trng::new`] 按 RM 21.3.1 完成上电第一次生成，构造后即可读取；
//! - 连续 8 次 [`Trng::next_u64`]（RM 21.3.2）：每组非全 0/全 1，且与
//!   上一组不同；8 组的按位 OR 非 0、按位 AND 非全 1（避免大面积固定
//!   位）；
//! - `next_u64` 的返回值与随后 [`Trng::read_u64`] 一致（结果确实来自
//!   `DATA0/DATA1`，`DATA1` 为高 32 位）；
//! - [`Trng::next_u32`] 可用，且生成结束后 `RNG_RUN` 已自清。
//!
//! 数值查看：`SAMPLES_LO`/`SAMPLES_HI`（8 组 64 位样本）、
//! `OR_BITS_LO`/`OR_BITS_HI`、`AND_BITS_LO`/`AND_BITS_HI` 与 `PASS` 是
//! `Atomic` static，可用调试器经 SWD 读取。
//!
//! 板测状态：**未板测**，样本值与生成耗时待上板记录。

#![no_std]
#![no_main]

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::{Peripherals, delay::Delay};

use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::trng::Trng;
use hc32_ddl_hal::{Config, clock};

/// 连续生成的样本数。
const SAMPLE_COUNT: usize = 8;

/// 连续生成的 64 位随机数样本低 32 位（供 SWD 查看）。
#[unsafe(no_mangle)]
static SAMPLES_LO: [AtomicU32; SAMPLE_COUNT] = [const { AtomicU32::new(0) }; SAMPLE_COUNT];
/// 连续生成的 64 位随机数样本高 32 位（供 SWD 查看）。
#[unsafe(no_mangle)]
static SAMPLES_HI: [AtomicU32; SAMPLE_COUNT] = [const { AtomicU32::new(0) }; SAMPLE_COUNT];
/// 全部样本按位 OR 的低 32 位（供 SWD 查看）。
#[unsafe(no_mangle)]
static OR_BITS_LO: AtomicU32 = AtomicU32::new(0);
/// 全部样本按位 OR 的高 32 位（供 SWD 查看）。
#[unsafe(no_mangle)]
static OR_BITS_HI: AtomicU32 = AtomicU32::new(0);
/// 全部样本按位 AND 的低 32 位（供 SWD 查看）。
#[unsafe(no_mangle)]
static AND_BITS_LO: AtomicU32 = AtomicU32::new(u32::MAX);
/// 全部样本按位 AND 的高 32 位（供 SWD 查看）。
#[unsafe(no_mangle)]
static AND_BITS_HI: AtomicU32 = AtomicU32::new(u32::MAX);
/// 全部断言是否通过（供 SWD 查看；通过后 LED 熄灭）。
#[unsafe(no_mangle)]
static PASS: AtomicBool = AtomicBool::new(false);

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(Config::default());
    let hc32_ddl_hal::peripherals::Peripherals { PA12, TRNG, .. } = p;

    // 低电平点亮：测试期间常亮，通过后熄灭。
    let mut led = Output::new(PA12, Level::Low, Drive::High);

    let mut delay = Delay::new(Peripherals::take().unwrap().SYST, clock::clocks().hclk.0);
    // 给指示灯和随机源一点上电稳定时间。
    delay.delay_ms(10);

    // RM 21.3.1：上电第一次生成由构造函数完成。
    let mut trng = Trng::new(TRNG).unwrap();
    assert!(!trng.is_busy(), "首次生成完成后 RNG_RUN 应已自清");

    let first = trng.read_u64();
    assert!(first != 0, "首次随机数不应为全 0");
    assert!(first != u64::MAX, "首次随机数不应为全 1");

    let mut previous = first;
    let mut or_bits = 0;
    let mut and_bits = u64::MAX;
    for i in 0..SAMPLE_COUNT {
        // RM 21.3.2：后续每次生成都重新打开随机源、两段配置后读取。
        let value = trng.next_u64().unwrap();
        // 读取路径与生成结果一致：DATA0 低 32 位、DATA1 高 32 位。
        assert_eq!(value, trng.read_u64(), "样本 {i} 读取结果不一致");
        assert_ne!(value, previous, "样本 {i} 与上一组相同");
        assert_ne!(value, 0, "样本 {i} 为全 0");
        assert_ne!(value, u64::MAX, "样本 {i} 为全 1");

        SAMPLES_LO[i].store(value as u32, Ordering::Relaxed);
        SAMPLES_HI[i].store((value >> 32) as u32, Ordering::Relaxed);
        or_bits |= value;
        and_bits &= value;
        previous = value;
    }
    assert_ne!(or_bits, 0, "8 组样本按位 OR 不应为 0");
    assert_ne!(and_bits, u64::MAX, "8 组样本按位 AND 不应全 1");

    // u32 便捷接口同样可用。
    let _ = trng.next_u32().unwrap();
    assert!(!trng.is_busy(), "生成结束后 RNG_RUN 应已自清");

    OR_BITS_LO.store(or_bits as u32, Ordering::Relaxed);
    OR_BITS_HI.store((or_bits >> 32) as u32, Ordering::Relaxed);
    AND_BITS_LO.store(and_bits as u32, Ordering::Relaxed);
    AND_BITS_HI.store((and_bits >> 32) as u32, Ordering::Relaxed);
    PASS.store(true, Ordering::Relaxed);

    // 通过：LED 熄灭并停机。
    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}
