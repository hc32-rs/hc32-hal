//! 频率与分频基础类型。
//!
//! 仿照 Embassy STM32 HAL 的 `time` 模块：`Hertz` 表达频率，
//! 实现 `Prescaler` 的分频枚举可以直接对 `Hertz` 做除法，
//! 例如 `sys / HclkPrescaler::Div8`。

use core::fmt;
use core::ops::{Div, Mul};
#[cfg(any(adc_ddl_v2, hsi2c_ddl_v1, lpuart_ddl_v4, trng_ddl_v1, rtc_ddl_v2_1))]
use core::time::Duration;

/// 频率，单位 Hz。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Hertz(pub u32);

impl Hertz {
    /// 以 Hz 构造。
    pub const fn hz(hz: u32) -> Self {
        Self(hz)
    }

    /// 以 kHz 构造。
    pub const fn khz(khz: u32) -> Self {
        Self(khz * 1_000)
    }

    /// 以 MHz 构造。
    pub const fn mhz(mhz: u32) -> Self {
        Self(mhz * 1_000_000)
    }
}

impl From<u32> for Hertz {
    fn from(hz: u32) -> Self {
        Self(hz)
    }
}

impl fmt::Display for Hertz {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} Hz", self.0)
    }
}

impl fmt::Debug for Hertz {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} Hz", self.0)
    }
}

impl Div<u32> for Hertz {
    type Output = Hertz;

    fn div(self, rhs: u32) -> Self::Output {
        Hertz(self.0 / rhs)
    }
}

impl Mul<u32> for Hertz {
    type Output = Hertz;

    fn mul(self, rhs: u32) -> Self::Output {
        Hertz(self.0 * rhs)
    }
}

impl Div<Hertz> for Hertz {
    type Output = u32;

    fn div(self, rhs: Hertz) -> Self::Output {
        self.0 / rhs.0
    }
}

/// 分频系数：`denom / num` 为实际分频比。
///
/// 实现该 trait 的分频枚举可用于 `Hertz / prescaler`。
pub trait Prescaler {
    /// 分子。
    fn num(&self) -> u32;

    /// 分母。
    fn denom(&self) -> u32;
}

impl<P: Prescaler> Div<P> for Hertz {
    type Output = Hertz;

    fn div(self, rhs: P) -> Self::Output {
        Hertz(self.0 * rhs.num() / rhs.denom())
    }
}

impl<P: Prescaler> Mul<P> for Hertz {
    type Output = Hertz;

    fn mul(self, rhs: P) -> Self::Output {
        Hertz(self.0 * rhs.denom() / rhs.num())
    }
}

// ---------------------------------------------------------------------------
// 阻塞轮询的超时预算
// ---------------------------------------------------------------------------

/// 一次轮询的 HCLK 周期数（保守估计）。
///
/// 轮询循环体是一次寄存器读 + 位测试 + 分支加一次递减与跳转，release
/// 构建下约 6~8 个 HCLK 周期，取 8 作为保守上界。
#[cfg(any(adc_ddl_v2, hsi2c_ddl_v1, lpuart_ddl_v4, trng_ddl_v1, rtc_ddl_v2_1))]
const POLL_COST_CYCLES: u64 = 8;

/// 阻塞轮询的超时预算（内部使用）。
///
/// 阻塞外设（ADC/HSI2C/LPUART/TRNG）没有独立的时间基准：本 HAL 的初始化路径不
/// 配置 SysTick，Cortex-M0+ 也没有 DWT 周期计数器，因此超时只能按
/// **轮询次数**估算——每次轮询按 [`POLL_COST_CYCLES`] 个 HCLK 周期
/// 折算。得到的超时是量级正确的近似值，不是精确墙钟时间；需要精确
/// 超时的应用应自行接 SysTick 或定时器。
#[cfg(any(adc_ddl_v2, hsi2c_ddl_v1, lpuart_ddl_v4, trng_ddl_v1, rtc_ddl_v2_1))]
pub(crate) struct PollTimeout {
    /// 剩余轮询次数。
    remaining: u32,
}

#[cfg(any(adc_ddl_v2, hsi2c_ddl_v1, lpuart_ddl_v4, trng_ddl_v1, rtc_ddl_v2_1))]
impl PollTimeout {
    /// 按时钟频率与目标时长折算轮询次数上限。
    ///
    /// `clock_hz` 为用于折算的时钟频率（Hz）；时长不足一次轮询时仍保留
    /// 1 次，保证「至少检查一次」。
    pub(crate) fn new(duration: Duration, clock_hz: u32) -> Self {
        let cycles = duration
            .as_secs()
            .saturating_mul(clock_hz as u64)
            .saturating_add(
                (duration.subsec_nanos() as u64).saturating_mul(clock_hz as u64) / 1_000_000_000,
            );
        let polls = (cycles / POLL_COST_CYCLES).clamp(1, u32::MAX as u64) as u32;
        Self { remaining: polls }
    }

    /// 消耗一次轮询；返回 `false` 表示预算已耗尽（超时）。
    pub(crate) fn tick(&mut self) -> bool {
        if self.remaining == 0 {
            return false;
        }
        self.remaining -= 1;
        true
    }
}
