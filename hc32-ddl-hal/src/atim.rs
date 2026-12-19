//! HC32L021 高级定时器 ATIM3 模式 0（RM Rev1.20 第 12 章）。
//!
//! 此外设的所有模式共用一个单例；当前只开放内部时钟计数。
use crate::clock::{PeripheralGate, enable_peripheral};
use crate::pac;
use crate::peripheral::{Peri, PeripheralType};

/// ATIM3 所有工作模式共享的物理外设。
#[derive(Copy, Clone)]
pub struct Atim3 {
    _private: (),
}
impl PeripheralType for Atim3 {}
impl Atim3 {
    /// 绕过单例检查取得 ATIM3。
    ///
    /// # Safety
    /// 调用方必须保证其他代码没有使用 ATIM3 的任何工作模式。
    pub unsafe fn steal() -> Peri<'static, Self> {
        unsafe { Peri::new_unchecked(Self { _private: () }) }
    }
}

/// 模式 0 预分频值。编码 7 对应 /256。
#[derive(Copy, Clone)]
#[repr(u8)]
pub enum Prescaler {
    Div1,
    Div2,
    Div4,
    Div8,
    Div16,
    Div32,
    Div64,
    Div256,
}

/// ATIM3 模式 0 内部时钟定时器。
pub struct Timer<'d> {
    _peri: Peri<'d, Atim3>,
}
impl<'d> Timer<'d> {
    /// 配置 16 位重载计数，周期为 `(65536 - reload) * prescaler / PCLK`。
    /// 计数从 `reload` 开始，构造后处于停止状态。
    pub fn new_reload(peri: Peri<'d, Atim3>, prescaler: Prescaler, reload: u16) -> Self {
        enable_peripheral(PeripheralGate::Atim3, true);
        let r = pac::ATIM3_MODE0;
        r.m0cr().modify(|w| w.set_cten(false));
        r.m0cr().modify(|w| {
            w.set_mode(0);
            w.set_md(true);
            w.set_ct(false);
            w.set_prs(prescaler as u8);
            w.set_togen(false);
            w.set_gate(false);
            w.set_uie(false);
        });
        r.dtr().modify(|w| w.set_moe(false));
        r.arr().write(|w| w.set_arr(reload));
        r.cnt().write(|w| w.set_cnt(reload));
        r.iclr().write(|w| w.set_uif(false));
        Self { _peri: peri }
    }
    /// 启动计数。
    pub fn start(&mut self) {
        pac::ATIM3_MODE0.m0cr().modify(|w| w.set_cten(true));
    }
    /// 停止计数。
    pub fn stop(&mut self) {
        pac::ATIM3_MODE0.m0cr().modify(|w| w.set_cten(false));
    }
    /// 读取计数值。
    pub fn count(&self) -> u16 {
        pac::ATIM3_MODE0.cnt().read().cnt()
    }
    /// 溢出标志。
    pub fn is_overflow(&self) -> bool {
        pac::ATIM3_MODE0.ifr().read().uif()
    }
    /// 清除溢出标志。
    pub fn clear_overflow(&mut self) {
        pac::ATIM3_MODE0.iclr().write(|w| w.set_uif(false));
    }
    /// 开关 ATIM3 溢出中断。
    pub fn enable_overflow_interrupt(&mut self, enable: bool) {
        pac::ATIM3_MODE0.m0cr().modify(|w| w.set_uie(enable));
    }
}
