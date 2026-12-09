//! 模拟电压比较器 VC。
//!
//! 两种寄存器布局按 IP 后端选择（AGENTS.md「HAL 源码布局与命名」），
//! 公开路径统一为 `hc32_ddl_hal::vc`，当前型号只编译其中一种：
//!
//! - **HC32L110**（`vc/ddl_v2_1`，RM 第 22 章）：共享 `VC_CR`、每通道
//!   `VCx_CR` 与 `VCx_OUT_CFG`、共享 `VC_IFR`；P/N 端各 8 路外部输入，
//!   N 端另有分压/温度传感器/ADC 参考/VCAP。
//! - **HC32L021**（`vc/ddl_v2_3`，RM 第 19 章）：每通道
//!   `VCx_CR0/CR1/CR2/SR` 与 `VC_TRIM`，无共享配置寄存器；P/N 端各 4 路
//!   外部输入，另有内置 64 阶分压与内核电压（VCORE）。
//!
//! 两布局的 P/N 输入、迟滞、偏置与中断触发位语义相近，但寄存器位置、
//! 分压公式与滤波模型不同，因此各自定义完整驱动；实例单例 [`VcPeri`]
//! 由本入口共用。
//!
//! 使用外部输入引脚前，须把引脚配置为模拟端口
//! （[`crate::gpio::Flex::set_as_analog`]）。

#[cfg(vc_ddl_v2_1)]
mod vc_v2_1;
#[cfg(vc_ddl_v2_1)]
pub use vc_v2_1::*;

#[cfg(vc_ddl_v2_3)]
mod vc_v2_3;
#[cfg(vc_ddl_v2_3)]
pub use vc_v2_3::*;

/// VC 实例单例。
#[derive(Copy, Clone)]
pub struct VcPeri {
    _private: (),
}

impl crate::peripheral::PeripheralType for VcPeri {}

impl VcPeri {
    /// 直接取得该实例，绕过 [`crate::init`] 的独占检查。
    ///
    /// # Safety
    ///
    /// 调用方须保证同一实例不被两处同时持有。
    pub unsafe fn steal() -> crate::peripheral::Peri<'static, Self> {
        unsafe { crate::peripheral::Peri::new_unchecked(Self { _private: () }) }
    }
}
