//! HC32L021 端口辅助功能（RM Rev1.20 §7.5.3）。
//!
//! GPIOAUX 与 GPIOA 共用时钟门控。滤波时钟为 PA00、PA08、PB00 三个
//! 滤波器共享；修改路由或滤波会影响正在使用对应信号的外设。外部信号
//! 的引脚复用、信号源使能及定时器本身仍需分别配置。

use crate::gpio::SealedPin;
use crate::{clock, gpio, pac, peripheral::Peri};

/// GPIOAUX 单例。
#[derive(Copy, Clone)]
pub struct GpioauxPeri {
    _private: (),
}
impl crate::peripheral::PeripheralType for GpioauxPeri {}
impl GpioauxPeri {
    /// 绕过独占检查取得单例。
    ///
    /// # Safety
    /// 调用者须保证不存在同一单例的其他持有者。
    pub const unsafe fn steal() -> Peri<'static, Self> {
        unsafe { Peri::new_unchecked(Self { _private: () }) }
    }
}

/// GPIOAUX 配置器。释放时保留寄存器配置。
pub struct Gpioaux<'d> {
    _peri: Peri<'d, GpioauxPeri>,
}
impl<'d> Gpioaux<'d> {
    /// 接管 GPIOAUX 并打开 GPIO 时钟门控，不改变配置。
    pub fn new(peri: Peri<'d, GpioauxPeri>) -> Self {
        clock::enable_gpio();
        Self { _peri: peri }
    }

    /// 配置红外输出极性；IR 功能与输出引脚需另行配置。
    pub fn set_ir_inverted(&mut self, inverted: bool) {
        cortex_m::interrupt::free(|_| pac::GPIOAUX.ctrl1().modify(|w| w.set_ir_pol(inverted)));
    }

    /// 设置三路共享的滤波时钟和各路开关（PB00 为复位脚）。
    /// 选择 RC256K 时调用方须确保该时钟已运行。滤波作用于整个 PAD
    /// 输入，包括复用外设；PA08 在 14 脚封装未引出。
    pub fn configure_filter(&mut self, config: FilterConfig) {
        pac::GPIOAUX.fltcfg().modify(|w| {
            w.set_fclk_sel(matches!(config.clock, FilterClock::Rc256k));
            w.set_fclk_div(config.divider as u8);
            w.set_pa0flt_en(config.pa00);
            w.set_pa8flt_en(config.pa08);
            w.set_pb0flt_en(config.pb00);
        });
    }

    /// 选择 CTIM0 ETR 输入。
    pub fn set_ctim0_etr(&mut self, source: Ctim0Etr) {
        pac::GPIOAUX.times().modify(|w| w.set_ctim0_e(source as u8));
    }
    /// 选择 CTIM1 ETR 输入。
    pub fn set_ctim1_etr(&mut self, source: Ctim1Etr) {
        pac::GPIOAUX.times().modify(|w| w.set_ctim1_e(source as u8));
    }
    /// 选择 ATIM3 ETR 输入。
    pub fn set_atim3_etr(&mut self, source: Atim3Etr) {
        pac::GPIOAUX.times().modify(|w| w.set_atim3_e(source as u8));
    }
    /// 选择 CTIM0 CH0 捕获输入。
    pub fn set_ctim0_capture(&mut self, source: Ctim0Capture) {
        pac::GPIOAUX
            .timcps()
            .modify(|w| w.set_ctim0_c0(source as u8));
    }
    /// 选择 CTIM1 CH0 捕获输入。
    pub fn set_ctim1_capture(&mut self, source: Ctim1Capture) {
        pac::GPIOAUX
            .timcps()
            .modify(|w| w.set_ctim1_c0(source as u8));
    }
    /// 选择 ATIM3 CH0A 捕获输入。
    pub fn set_atim3_capture(&mut self, source: Atim3Capture) {
        pac::GPIOAUX
            .timcps()
            .modify(|w| w.set_atim3_c0a(source as u8));
    }

    /// 在 PA14 输出所选时钟。PA14 默认为 SWCLK，必须先调用
    /// [`crate::clock::set_swd_pin_gpio`] 切换调试脚；这会断开 SWD。
    /// 调用方负责使所选时钟源运行。释放返回值时引脚恢复模拟输入。
    pub fn tclk_output<'p>(
        &mut self,
        pin: Peri<'p, crate::peripherals::PA14>,
        source: TclkSource,
        divider: TclkDivider,
    ) -> TclkOutput<'p> {
        pac::GPIOAUX.ctrl2().modify(|w| {
            w.set_tclk_sel(source as u8);
            w.set_tclk_div(divider as u8);
        });
        let id = pin.pin_id();
        let pin = gpio::Flex::new(pin);
        gpio::set_pin_af(id, 7, false, gpio::Pull::None, gpio::OutputLevel::Keep);
        TclkOutput { _pin: pin }
    }
}

/// PA14 的 TCLK 输出；释放时恢复模拟输入。
pub struct TclkOutput<'d> {
    _pin: gpio::Flex<'d>,
}
/// TCLK 输出源（RM §7.5.3.2）。
#[repr(u8)]
#[derive(Clone, Copy)]
pub enum TclkSource {
    /// RC48M 振荡器。
    Rc48m = 0,
    /// RCL 振荡器。
    Rcl = 1,
    /// HCLK。
    Hclk = 2,
    /// XTL 振荡器。
    Xtl = 3,
}
/// TCLK 输出分频。
#[repr(u8)]
#[derive(Clone, Copy)]
pub enum TclkDivider {
    /// 不分频。
    Div1 = 0,
    /// 二分频。
    Div2 = 1,
    /// 四分频。
    Div4 = 2,
    /// 八分频。
    Div8 = 3,
}
/// 滤波时钟源。
#[derive(Clone, Copy)]
pub enum FilterClock {
    /// HCLK。
    Hclk,
    /// RC256K。
    Rc256k,
}
/// 滤波时钟分频。
#[repr(u8)]
#[derive(Clone, Copy)]
pub enum FilterDivider {
    /// 不分频。
    Div1 = 0,
    /// 四分频。
    Div4 = 1,
    /// 十六分频。
    Div16 = 2,
    /// 六十四分频。
    Div64 = 3,
}
/// 输入滤波配置。
#[derive(Clone, Copy)]
pub struct FilterConfig {
    /// 共享时钟源。
    pub clock: FilterClock,
    /// 共享分频。
    pub divider: FilterDivider,
    /// PA00 输入滤波。
    pub pa00: bool,
    /// PA08 输入滤波。
    pub pa08: bool,
    /// PB00 输入滤波（复位脚）。
    pub pb00: bool,
}
impl Default for FilterConfig {
    fn default() -> Self {
        Self {
            clock: FilterClock::Hclk,
            divider: FilterDivider::Div1,
            pa00: false,
            pa08: false,
            pb00: false,
        }
    }
}

macro_rules! sources {
    ($name:ident, $doc:literal, {$($variant:ident = $value:expr => $description:literal),+ $(,)?}) => {
        #[doc = $doc]
        #[repr(u8)]
        #[derive(Clone, Copy)]
        pub enum $name { $(#[doc = $description] $variant = $value),+ }
    };
}
sources!(Ctim0Etr, "CTIM0 ETR 输入源。", { Pin = 0 => "复用引脚。", Lpuart0Rx = 1 => "LPUART0 RX。", Vc0 = 2 => "VC0 输出。", Lvd = 3 => "LVD 输出。" });
sources!(Ctim1Etr, "CTIM1 ETR 输入源。", { Pin = 0 => "复用引脚。", Lpuart1Rx = 1 => "LPUART1 RX。", Vc1 = 2 => "VC1 输出。" });
sources!(Atim3Etr, "ATIM3 ETR 输入源。", { Pin = 0 => "复用引脚。", Lpuart0Rx = 1 => "LPUART0 RX。", Lpuart1Rx = 2 => "LPUART1 RX。", Vc0 = 3 => "VC0 输出。", Lvd = 4 => "LVD 输出。" });
sources!(Ctim0Capture, "CTIM0 CH0 捕获输入源。", { Pin = 0 => "复用引脚。", Lpuart1Rx = 1 => "LPUART1 RX。", Vc1 = 2 => "VC1 输出。", Lvd = 3 => "LVD 输出。" });
sources!(Ctim1Capture, "CTIM1 CH0 捕获输入源。", { Pin = 0 => "复用引脚。", Lpuart0Rx = 1 => "LPUART0 RX。", Vc0 = 2 => "VC0 输出。" });
sources!(Atim3Capture, "ATIM3 CH0A 捕获输入源。", { Pin = 0 => "复用引脚。", Lpuart0Rx = 1 => "LPUART0 RX。", Lpuart1Rx = 2 => "LPUART1 RX。", Vc1 = 3 => "VC1 输出。" });
