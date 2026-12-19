//! HC32L021 复合定时器（RM Rev1.20 第 11 章）。
//!
//! 每个 CTIM 包含三个 BTIM；与 GTIM 共享硬件，故以整个 CTIM 为单位
//! 独占。当前只开放内部时钟定时及内部比较，不配置外部引脚。

use crate::clock::{PeripheralGate, enable_peripheral};
use crate::pac;
use crate::peripheral::{Peri, PeripheralType};

macro_rules! instance {
    ($name:ident, $gate:ident, $select:ident, $a:ident, $b:ident, $c:ident, $gtim:ident) => {
        #[doc = "复合定时器单例。"]
        #[derive(Copy, Clone)]
        pub struct $name {
            _private: (),
        }
        impl PeripheralType for $name {}
        impl $name {
            /// 绕过初始化的单例检查。
            ///
            /// # Safety
            /// 调用方须保证整个 CTIM 及其所有寄存器视图均未被其他代码使用。
            pub unsafe fn steal() -> Peri<'static, Self> {
                unsafe { Peri::new_unchecked(Self { _private: () }) }
            }
        }
        impl sealed::Instance for $name {
            fn init() {
                enable_peripheral(PeripheralGate::$gate, true);
                crate::clock::sysctrl_v2_3::modify_sysctrl1(|w| w.$select(true));
            }
            fn registers() -> [pac::btim_ddl_v1::Btim; 3] {
                [pac::$a, pac::$b, pac::$c]
            }
            #[cfg(ctim_l021_gtim)]
            fn init_gtim() {
                enable_peripheral(PeripheralGate::$gate, true);
                crate::clock::sysctrl_v2_3::modify_sysctrl1(|w| w.$select(false));
            }
            #[cfg(ctim_l021_gtim)]
            fn gtim() -> pac::gtim_ddl_v1_1::Gtim {
                pac::$gtim
            }
        }
        impl Instance for $name {}
    };
}

mod sealed {
    pub trait Instance {
        fn init();
        fn registers() -> [crate::pac::btim_ddl_v1::Btim; 3];
        #[cfg(ctim_l021_gtim)]
        fn init_gtim();
        #[cfg(ctim_l021_gtim)]
        fn gtim() -> crate::pac::gtim_ddl_v1_1::Gtim;
    }
}
/// CTIM 实例。
pub trait Instance: sealed::Instance + PeripheralType {}
instance!(
    Ctim0,
    Ctim0,
    set_ctimer0_fun_sel,
    BTIM0,
    BTIM1,
    BTIM2,
    GTIM0
);
instance!(
    Ctim1,
    Ctim1,
    set_ctimer1_fun_sel,
    BTIM3,
    BTIM4,
    BTIM5,
    GTIM1
);

/// 一组中的定时器编号。
#[derive(Copy, Clone)]
pub enum Channel {
    First,
    Second,
    Third,
}
impl Channel {
    fn index(self) -> usize {
        self as usize
    }
}

/// BTIM 三路定时器，持有整个 CTIM 的独占权。
pub struct BasicTimers<'d, T: Instance> {
    _peri: Peri<'d, T>,
}
impl<'d, T: Instance> BasicTimers<'d, T> {
    /// 开启时钟，选择 BTIM 模式，并停止、清除三路定时器。
    pub fn new(peri: Peri<'d, T>) -> Self {
        T::init();
        for r in T::registers() {
            r.cr().write(|w| w.0 = 0);
            r.ier().write(|w| w.0 = 0);
            r.icr().write(|w| w.0 = 0);
            r.cnt().write(|w| w.set_cnt(0));
        }
        Self { _peri: peri }
    }
    fn reg(&self, channel: Channel) -> pac::btim_ddl_v1::Btim {
        T::registers()[channel.index()]
    }
    /// 配置内部时钟。预分频为 2 的 `prescaler_log2` 次方（0..=15），
    /// 溢出周期为 `(reload + 1) * 2^prescaler_log2 / PCLK`。
    /// 配置时停止计数并将计数器和中断标志清零。
    pub fn configure(&mut self, channel: Channel, prescaler_log2: u8, reload: u16, one_shot: bool) {
        assert!(prescaler_log2 <= 15);
        let r = self.reg(channel);
        r.cr().write(|w| {
            w.set_prs(prescaler_log2);
            w.set_ost(one_shot);
        });
        r.ier().write(|w| w.0 = 0);
        r.cnt().write(|w| w.set_cnt(0));
        r.arr().write(|w| w.set_arr(reload));
        r.icr().write(|w| w.0 = 0);
    }
    /// 启动计数。
    pub fn start(&mut self, channel: Channel) {
        self.reg(channel).cr().modify(|w| w.set_cen(true));
    }
    /// 停止计数。
    pub fn stop(&mut self, channel: Channel) {
        self.reg(channel).cr().modify(|w| w.set_cen(false));
    }
    /// 是否正在计数；单次模式溢出后硬件清零此位。
    pub fn is_running(&self, channel: Channel) -> bool {
        self.reg(channel).cr().read().cen()
    }
    /// 当前计数值。
    pub fn count(&self, channel: Channel) -> u16 {
        self.reg(channel).cnt().read().cnt()
    }
    /// 溢出标志。
    pub fn is_overflow(&self, channel: Channel) -> bool {
        self.reg(channel).ifr().read().ui()
    }
    /// 清除溢出标志，同时保留触发标志。
    pub fn clear_overflow(&mut self, channel: Channel) {
        self.reg(channel).icr().write(|w| w.0 = 2);
    }
    /// 设置溢出中断使能。三路共用 CTIM 的 NVIC 中断。
    pub fn enable_overflow_interrupt(&mut self, channel: Channel, enabled: bool) {
        self.reg(channel).ier().modify(|w| w.set_ui(enabled));
    }
}

/// GTIM 的四个比较通道。
#[cfg(ctim_l021_gtim)]
#[derive(Copy, Clone)]
pub enum CompareChannel {
    Ch0,
    Ch1,
    Ch2,
    Ch3,
}

/// GTIM 内部比较输出模式。外部引脚复用目前不由本驱动配置。
#[cfg(ctim_l021_gtim)]
#[derive(Copy, Clone)]
#[repr(u8)]
pub enum CompareMode {
    /// 禁用比较。
    Disabled = 0,
    /// 强制低电平。
    Low = 4,
    /// 强制高电平。
    High = 5,
    /// CNT 大于等于比较值时输出高电平。
    PwmNormal = 6,
    /// CNT 小于比较值时输出高电平。
    PwmInverted = 7,
}

/// GTIM 通用定时器，独占整个 CTIM，不能同时作为三路 BTIM 使用。
#[cfg(ctim_l021_gtim)]
pub struct GeneralTimer<'d, T: Instance> {
    _peri: Peri<'d, T>,
}
#[cfg(ctim_l021_gtim)]
impl<'d, T: Instance> GeneralTimer<'d, T> {
    /// 开启 CTIM 时钟，选择 GTIM 模式并停止和清除定时器。
    pub fn new(peri: Peri<'d, T>) -> Self {
        T::init_gtim();
        let r = T::gtim();
        r.cr0().write(|w| w.0 = 0);
        r.cr1().write(|w| w.0 = 0);
        r.ier().write(|w| w.0 = 0);
        r.cmmr().write(|w| w.0 = 0);
        r.icr().write(|w| w.0 = 0);
        r.cnt().write(|w| w.set_cnt(0));
        Self { _peri: peri }
    }
    /// 配置 PCLK 定时：周期为 `(reload + 1) * 2^prescaler_log2 / PCLK`。
    /// 定时器被停止，计数值、标志与中断使能清零。
    pub fn configure(&mut self, prescaler_log2: u8, reload: u16, one_shot: bool) {
        assert!(prescaler_log2 <= 15);
        let r = T::gtim();
        r.cr0().write(|w| {
            w.set_prs(prescaler_log2);
            w.set_ost(one_shot);
        });
        r.ier().write(|w| w.0 = 0);
        r.cnt().write(|w| w.set_cnt(0));
        r.arr().write(|w| w.set_arr(reload));
        r.icr().write(|w| w.0 = 0);
    }
    /// 配置比较通道与比较值，其他通道保持不变。
    /// 手册未说明运行中修改的生效时序；需要确定相位时应先停止计数。
    pub fn configure_compare(&mut self, channel: CompareChannel, mode: CompareMode, value: u16) {
        let r = T::gtim();
        match channel {
            CompareChannel::Ch0 => r.ccr0().write(|w| w.set_ccr(value)),
            CompareChannel::Ch1 => r.ccr1().write(|w| w.set_ccr(value)),
            CompareChannel::Ch2 => r.ccr2().write(|w| w.set_ccr(value)),
            CompareChannel::Ch3 => r.ccr3().write(|w| w.set_ccr(value)),
        }
        let shift = (channel as u32) * 4;
        r.cmmr()
            .modify(|w| w.0 = (w.0 & !(7 << shift)) | ((mode as u32) << shift));
    }
    /// 启动定时器。
    pub fn start(&mut self) {
        T::gtim().cr0().modify(|w| w.set_cen(true));
    }
    /// 停止定时器。
    pub fn stop(&mut self) {
        T::gtim().cr0().modify(|w| w.set_cen(false));
    }
    /// 是否正在计数。
    pub fn is_running(&self) -> bool {
        T::gtim().cr0().read().cen()
    }
    /// 读取计数值。
    pub fn count(&self) -> u16 {
        T::gtim().cnt().read().cnt()
    }
    /// 溢出标志。
    pub fn is_overflow(&self) -> bool {
        T::gtim().ifr().read().ui()
    }
    /// 清除溢出标志，不清其他事件。
    pub fn clear_overflow(&mut self) {
        T::gtim().icr().write(|w| w.0 = 0x3e);
    }
    /// 设置溢出中断使能。
    pub fn enable_overflow_interrupt(&mut self, enabled: bool) {
        T::gtim().ier().modify(|w| w.set_ui(enabled));
    }
}
