//! HC32L021 CTRIM 低功耗定时模式（RM Rev1.20 第 10 章）。
//!
//! CTRIM 的校准和定时模式共享寄存器，整个外设作为一个单例持有。
//! RCL 源必须由时钟模块事先开启并稳定，使用期间不得关闭。
//! RM 10.5.5 对使能时更改 CR1 的描述未明确 EN 自身的停止操作，
//! 本驱动按 SDK 的关闭顺序清 EN；首次装载和重启相位手册未说明。

use crate::clock::{PeripheralGate, enable_peripheral};
use crate::pac;
use crate::peripheral::{Peri, PeripheralType};

/// CTRIM 物理外设单例。
#[derive(Copy, Clone)]
pub struct CtrimPeri {
    _private: (),
}
impl PeripheralType for CtrimPeri {}
impl CtrimPeri {
    /// 绕过单例检查取得 CTRIM。
    ///
    /// # Safety
    /// 调用方必须保证没有其他代码使用 CTRIM 的定时或校准功能。
    pub unsafe fn steal() -> Peri<'static, Self> {
        unsafe { Peri::new_unchecked(Self { _private: () }) }
    }
}

/// 定时器时钟源。
#[derive(Copy, Clone)]
pub enum ClockSource {
    /// 外设总线时钟；DeepSleep 中不可用。
    Pclk,
    /// 片内低速 RCL；由时钟配置预先使能并等待稳定。
    Rcl,
}

/// CTRIM 定时器：从 ARR 向下计数，下溢后重装，周期为
/// `(ARR + 1) * 2^prescaler_log2 / source_hz`。
pub struct LowPowerTimer<'d> {
    _peri: Peri<'d, CtrimPeri>,
}
impl<'d> LowPowerTimer<'d> {
    /// 选择时钟并配置计数器。分频编码范围为 1..=15（/2 至 /32768）。
    /// RCL 必须已开启且稳定；可通过将系统时钟配置为 RCL 达成。
    ///
    /// # Panics
    /// 分频超出范围，或选择了尚未开启、稳定的 RCL。
    pub fn new(
        peri: Peri<'d, CtrimPeri>,
        source: ClockSource,
        prescaler_log2: u8,
        reload: u16,
    ) -> Self {
        assert!((1..=15).contains(&prescaler_log2));
        let src = match source {
            ClockSource::Pclk => 3,
            ClockSource::Rcl => {
                assert!(
                    crate::clock::sysctrl_v2_3::read_sysctrl0().rcl_en()
                        && crate::clock::sysctrl_v2_3::read_rcl_cr().stable(),
                    "ctrim: RCL 未开启或未稳定"
                );
                4
            }
        };
        enable_peripheral(PeripheralGate::Ctrim, true);
        let r = pac::CTRIM;
        r.cr1().modify(|w| w.set_en(false));
        r.ier().write(|w| w.0 = 0);
        r.cr0().write(|w| w.set_src(src));
        r.cr1().write(|w| {
            w.set_md(3);
            w.set_prs(prescaler_log2);
        });
        r.arr().write(|w| w.set_arr(reload));
        r.icr().write(|w| w.0 = 0);
        Self { _peri: peri }
    }
    /// 启动计数。
    pub fn start(&mut self) {
        pac::CTRIM.cr1().modify(|w| w.set_en(true));
    }
    /// 停止计数。
    pub fn stop(&mut self) {
        pac::CTRIM.cr1().modify(|w| w.set_en(false));
    }
    /// 当前使能状态。
    pub fn is_running(&self) -> bool {
        pac::CTRIM.cr1().read().en()
    }
    /// 当前计数值。
    pub fn count(&self) -> u16 {
        pac::CTRIM.cnt().read().cnt()
    }
    /// 下溢标志。
    pub fn is_underflow(&self) -> bool {
        pac::CTRIM.isr().read().ud()
    }
    /// 清除下溢标志，保留其他标志。
    pub fn clear_underflow(&mut self) {
        pac::CTRIM.icr().write(|w| w.0 = 0x3e);
    }
    /// 开关下溢中断；NVIC 中断为 CTRIM_CLKDET。
    pub fn enable_underflow_interrupt(&mut self, enable: bool) {
        pac::CTRIM.ier().modify(|w| w.set_ud(enable));
    }
}
