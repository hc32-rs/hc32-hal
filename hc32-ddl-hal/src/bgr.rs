//! 带隙基准 BGR（HC32L110，BGR `ddl_v1`，基址 0x4000_2400，RM 第 24 章）。
//!
//! BGR 输出内部高精度 1.5V/2.5V 参考电压（RM 24.1），供 ADC 参考电压、
//! VC 偏置电流与内部温度传感器使用。整个 IP 只有 BGR_CR 一个寄存器
//! （偏移 0x000；RM 第 24 章寄存器表把偏移写成 0x078，与同章 24.1 节及
//! SDK 设备头矛盾，见差异台账）。
//!
//! 依赖与上电时序（RM 24.1 注）：
//!
//! - BGR 与 ADC 共用 PERI_CLKEN.ADC 门控（位 16，RM 3.5.8）；门控为 0
//!   时 BGR_CR 不可操作。本驱动构造时打开该门控，与 ADC 驱动互不干扰
//!   （读-改-写同一位）。
//! - BGR 使能后约 **20us** 输出才稳定（RM 24.1 注 2；RM 22.3 同写约
//!   20us，仅 VCx_BIAS_SEL 注写约 30us，见差异台账），稳定前不得让
//!   ADC/VC 使用内部参考。crate 无通用延时设施，由应用保证等待时长。
//! - 使用 ADC 时必须使能 BGR（RM 24.1 注 3）；VC 的 10uA/20uA 偏置档与
//!   温度传感器/ADC 参考输入同样依赖 BGR（RM 22.3/22.6.1）。对应驱动
//!   在 API 上要求持有 [`Bgr`]（如 [`crate::adc::Adc::new`]）或在文档中
//!   声明依赖。

use crate::clock::{PeripheralGate, enable_peripheral};
use crate::pac;
use crate::peripheral::Peri;

/// BGR 驱动。
///
/// 以 `pac::BGR` 单例构造；门控（PERI_CLKEN.ADC，与 ADC 共用）在构造时
/// 开启，不可关闭（无 driver-level 释放语义，与 Embassy rcc 门控同约定）。
pub struct Bgr<'d> {
    /// 持有实例单例维持独占；寄存器访问经 PAC 全局常量。
    #[allow(dead_code)]
    peri: Peri<'d, BgrPeri>,
}

impl<'d> Bgr<'d> {
    /// 取得 BGR 驱动并开启其门控（PERI_CLKEN.ADC，RM 3.5.8 位 16）。
    ///
    /// BGR 复位为关闭；用 [`enable`](Self::enable) 使能基准输出。
    pub fn new(peri: Peri<'d, BgrPeri>) -> Self {
        // RM 24.1 注 1：PERI_CLKEN.ADC 为 1 时才能操作 BGR_CR。
        enable_peripheral(PeripheralGate::Adc, true);
        Self { peri }
    }

    /// 使能 BGR 基准输出（BGR_CR.BGR_EN，RM 24.1 位 0）。
    ///
    /// 使能后约 20us 输出稳定（见模块文档）；关闭 ADC/VC 不用内部参考时
    /// 可 [`disable`](Self::disable) 省电。
    pub fn enable(&mut self) {
        pac::BGR.cr().modify(|w| w.set_bgr_en(true));
    }

    /// 关闭 BGR 基准输出（BGR_CR.BGR_EN = 0）。
    pub fn disable(&mut self) {
        pac::BGR.cr().modify(|w| w.set_bgr_en(false));
    }

    /// BGR 基准是否已使能（BGR_CR.BGR_EN）。
    pub fn is_enabled(&self) -> bool {
        pac::BGR.cr().read().bgr_en()
    }

    /// 使能内部温度传感器（BGR_CR.TS_EN，RM 24.1 位 1）。
    ///
    /// 温度传感器输出经 ADC 通道 [`crate::adc::Channel::TempSensor`] 测量
    /// （RM 21.9）。TS 需要 BGR 支持且自身约 20us 启动稳定；VC 的 N 端
    /// 温度传感器输入（`n_sel = 1001`）同样要求使能。
    pub fn enable_temperature_sensor(&mut self) {
        pac::BGR.cr().modify(|w| {
            w.set_bgr_en(true);
            w.set_ts_en(true);
        });
    }

    /// 关闭内部温度传感器（BGR_CR.TS_EN = 0），保留 BGR 基准。
    pub fn disable_temperature_sensor(&mut self) {
        pac::BGR.cr().modify(|w| w.set_ts_en(false));
    }

    /// 内部温度传感器是否已使能（BGR_CR.TS_EN）。
    pub fn temperature_sensor_enabled(&self) -> bool {
        pac::BGR.cr().read().ts_en()
    }
}

/// BGR 实例单例。
#[derive(Copy, Clone)]
pub struct BgrPeri {
    _private: (),
}

impl crate::peripheral::PeripheralType for BgrPeri {}

impl BgrPeri {
    /// 直接取得该实例，绕过 [`crate::init`] 的独占检查。
    ///
    /// # Safety
    ///
    /// 调用方须保证同一实例不被两处同时持有。
    pub unsafe fn steal() -> Peri<'static, Self> {
        unsafe { Peri::new_unchecked(Self { _private: () }) }
    }
}
