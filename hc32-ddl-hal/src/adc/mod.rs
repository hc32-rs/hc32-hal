//! 模数转换器 ADC。
//!
//! 两种寄存器布局按 IP 后端选择（AGENTS.md「HAL 源码布局与命名」），
//! 公开路径统一为 `hc32_ddl_hal::adc`，当前型号只编译其中一种：
//!
//! - **HC32L110**（`adc/ddl_v4`，RM 第 21 章）：单次转换、连续/扫描、
//!   累加、结果比较与外部自动触发；11 路通道（AIN0~AIN8、1/3 VCC、
//!   内置温度传感器）与 4 种参考源。参考电压与温度传感器依赖 BGR，
//!   [`Adc::new`] 要求持有已使能的 `crate::bgr::Bgr`。
//! - **HC32L021**（`adc/ddl_v2`，RM 第 18 章）：只有 SQR 扫描转换一种
//!   转换方式（最多 4 个转换槽，每槽任选通道）；10 路通道（AIN0~AIN7、
//!   VCAP、AVCC/3），参考电压为 AVCC 或 EXVREF 引脚，不依赖 BGR。
//!
//! 两布局只在 ADC 时钟分频上重叠：`ADC_CR0` 的 2 位分频字段（HC32L110
//! 称 `CLKSEL`，HC32L021 称 `CLKDIV`）编码相同，对应共用的
//! [`ClockDiv`]。实例单例 [`AdcPeri`] 与引脚映射 trait [`AinPin`] 与
//! 布局无关，也由本入口定义；其余类型（参考电压、采样时间、通道、
//! 触发源、配置与错误）随布局不同，定义在各自后端。
//!
//! 两个布局对引脚的要求一致：外部通道引脚须经
//! [`crate::gpio::Flex::set_as_analog`] 配置为模拟端口。

#[cfg(adc_ddl_v4)]
mod adc_v4;
#[cfg(adc_ddl_v4)]
pub use adc_v4::*;

#[cfg(adc_ddl_v2)]
mod adc_v2;
#[cfg(adc_ddl_v2)]
pub use adc_v2::*;

/// ADC 时钟分频（`ADC_CR0` 的 2 位分频字段：HC32L110 为 `CLKSEL`，
/// RM 21.10.1 位 3:2；HC32L021 为 `CLKDIV`，RM 18.5.2 位 3:2）：
/// ADC 时钟 = PCLK / N。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ClockDiv {
    /// PCLK 不分频（编码 00）。
    Div1,
    /// PCLK / 2（编码 01）。
    Div2,
    /// PCLK / 4（编码 10）。
    Div4,
    /// PCLK / 8（编码 11）。
    Div8,
}

impl ClockDiv {
    const fn encode(self) -> u8 {
        match self {
            ClockDiv::Div1 => 0,
            ClockDiv::Div2 => 1,
            ClockDiv::Div4 => 2,
            ClockDiv::Div8 => 3,
        }
    }

    /// 分频系数。
    pub const fn divider(self) -> u32 {
        match self {
            ClockDiv::Div1 => 1,
            ClockDiv::Div2 => 2,
            ClockDiv::Div4 => 4,
            ClockDiv::Div8 => 8,
        }
    }
}

/// ADC 外部输入引脚能力：引脚单例到 AIN 通道号的映射。
///
/// 每种布局在自己的后端文件里为已引出的引脚实现本 trait（映射出处见
/// 各后端：HC32L110 为 RM 21.10.1 与 RM 表 6-2，HC32L021 为 RM 18.5.3
/// CH0MUX 位表与 DS 引脚表）。使用对应通道前，引脚须经
/// [`crate::gpio::Flex::set_as_analog`] 配置为模拟端口（PxADS = 1）；
/// 封装未引出的 AIN 引脚不实现本 trait。
pub trait AinPin: crate::gpio::Pin {
    /// AIN 通道号（对应各布局 `Channel` 的 `Ain0`、`Ain1`…）。
    const CHANNEL: u8;
}

/// ADC 实例单例。
#[derive(Copy, Clone)]
pub struct AdcPeri {
    _private: (),
}

impl crate::peripheral::PeripheralType for AdcPeri {}

impl AdcPeri {
    /// 直接取得该实例，绕过 [`crate::init`] 的独占检查。
    ///
    /// # Safety
    ///
    /// 调用方须保证同一实例不被两处同时持有。
    pub unsafe fn steal() -> crate::peripheral::Peri<'static, Self> {
        unsafe { crate::peripheral::Peri::new_unchecked(Self { _private: () }) }
    }
}
