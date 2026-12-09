//! 模拟电压比较器 VC（HC32L021，VC `ddl_v2_3`，基址 0x4000_2800，RM 第
//! 19 章）。
//!
//! 片内两个通用电压比较器 VC0/VC1（中断号 26/27）：`+` 端输入高于 `-`
//! 端时输出高电平（RM 19.1）。特性：
//!
//! - 每路 P/N 端各 4 路外部输入，另有内置 64 阶电阻分压输出与内核电压
//!   （VCORE）输入（RM 19.4.3，见 [`InputP`]/[`InputN`]）；
//! - 每路独立的迟滞（10/20/30mV）与四档偏置功耗（偏置越大响应越快，
//!   RM 19.4.2）；
//! - 数字滤波：2~4096 个滤波时钟周期、滤波时钟可选 RC256K/PCLK、四种
//!   滤波模式（普通/滤峰/滤谷/滤刺，RM 19.3.3/19.4.3）；
//! - 输出极性可选，支持窗口比较与 ATIM3 空白窗口，滤波后信号可送
//!   ATIM3 REFCLR/刹车（VCx_CR2，RM 19.3.5~19.3.7/19.4.4）；
//! - 比较结果可经引脚输出（VC0_OUT/VC1_OUT，见 [`VcOutPin`]）；
//! - 中断触发方式为 FALLING/RISING/LEVEL 三个独立使能位（RM 19.4.3）。
//!
//! 分压器：`VCx_CR0.DIV/DIVEN` 的 Vref 固定为 AVCC，输出 =
//! DIV/64 × AVCC（RM 19.4.2，注意与 L110 的 (DIV+1)/64 不同），
//! 可作为 P/N 端的 `Divider` 输入。RM 注明 DIV/DIVEN 由 VC0/VC1
//! 共用（两个寄存器中重复出现），本驱动对两个 CR0 同步读-改-写。
//!
//! 本系列没有 BGR 外设，偏置与输入不依赖 BGR；偏置档位只是功耗/响应
//! 速度的选择（RM 19.3.2）。
//!
//! VC 使用 `PERI_CLKEN0.VC` 门控（位 17，RM 6.6.9），构造时开启。
//!
//! 引脚映射（手写，出处：RM 19.4.3 与 DS Rev1.20 第 3 章引脚表）：
//!
//! | 通道 | VC0 | VC1 |
//! | --- | --- | --- |
//! | CH0 | PA00 | PA01（仅 20 引脚） |
//! | CH1 | PA02 | PA03 |
//! | CH2 | PA08（仅 20 引脚） | PA10 |
//! | CH3 | PA15（仅 20 引脚） | PA12 |
//!
//! 输出：VC0_OUT = PA14（SEL 4）、VC1_OUT = PA15（SEL 4，仅 20 引脚）。
//! PA14 与 SWCLK 复用，输出前须先 [`crate::clock::set_swd_pin_gpio`]。
//!
//! 偏移微调：VC_TRIM 的 TRIM0/TRIM1 校准值保存在 Flash
//! 0x001007C0~0x001007C3（按被比较电压相对 1/2 AVCC 选择，RM 19.4.6），
//! 由应用读出后经 [`VcChannel::set_trim`] 写入。

use crate::clock::{PeripheralGate, enable_peripheral};
use crate::pac;
use crate::peripheral::Peri;

use super::VcPeri;

/// 比较器迟滞（VCx_CR0.HYS，RM 19.4.2）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Hysteresis {
    /// 无迟滞（编码 00）。
    None,
    /// 约 10mV（编码 01）。
    Mv10,
    /// 约 20mV（编码 10）。
    Mv20,
    /// 约 30mV（编码 11）。
    Mv30,
}

impl Hysteresis {
    const fn encode(self) -> u8 {
        match self {
            Hysteresis::None => 0,
            Hysteresis::Mv10 => 1,
            Hysteresis::Mv20 => 2,
            Hysteresis::Mv30 => 3,
        }
    }
}

/// 比较器偏置功耗档（VCx_CR0.BIAS，RM 19.4.2）：档位越大响应越快。
///
/// 具体电流规格见 DS「电气特性-VC 特性」；本系列没有 BGR，不涉及
/// 内部参考依赖。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Bias {
    /// 低功耗档（编码 00），响应最慢。
    Low,
    /// 中低功耗档（编码 01）。
    MediumLow,
    /// 中功耗档（编码 10）。
    Medium,
    /// 高功耗档（编码 11），响应最快。
    High,
}

impl Bias {
    const fn encode(self) -> u8 {
        match self {
            Bias::Low => 0,
            Bias::MediumLow => 1,
            Bias::Medium => 2,
            Bias::High => 3,
        }
    }
}

/// 数字滤波时间（VCx_CR1.FLTTIME，RM 19.4.3）：N 为滤波时钟周期数。
///
/// 编码 0 关闭滤波；编码 1~11 对应 N = 2^编码，编码 12~15 硬件都按
/// N = 4096 处理，本驱动只开放 [`Cycles4096`](Self::Cycles4096)（编码 12）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FilterTime {
    /// 数字滤波无效（编码 0）。
    Disabled,
    /// 2 个滤波时钟周期（编码 1）。
    Cycles2,
    /// 4 个周期（编码 2）。
    Cycles4,
    /// 8 个周期（编码 3）。
    Cycles8,
    /// 16 个周期（编码 4）。
    Cycles16,
    /// 32 个周期（编码 5）。
    Cycles32,
    /// 64 个周期（编码 6）。
    Cycles64,
    /// 128 个周期（编码 7）。
    Cycles128,
    /// 256 个周期（编码 8）。
    Cycles256,
    /// 512 个周期（编码 9）。
    Cycles512,
    /// 1024 个周期（编码 10）。
    Cycles1024,
    /// 2048 个周期（编码 11）。
    Cycles2048,
    /// 4096 个周期（编码 12）。
    Cycles4096,
}

impl FilterTime {
    const fn encode(self) -> u8 {
        match self {
            FilterTime::Disabled => 0,
            FilterTime::Cycles2 => 1,
            FilterTime::Cycles4 => 2,
            FilterTime::Cycles8 => 3,
            FilterTime::Cycles16 => 4,
            FilterTime::Cycles32 => 5,
            FilterTime::Cycles64 => 6,
            FilterTime::Cycles128 => 7,
            FilterTime::Cycles256 => 8,
            FilterTime::Cycles512 => 9,
            FilterTime::Cycles1024 => 10,
            FilterTime::Cycles2048 => 11,
            FilterTime::Cycles4096 => 12,
        }
    }

    /// 滤波周期数（关闭时为 0）。
    pub const fn cycles(self) -> u16 {
        match self {
            FilterTime::Disabled => 0,
            FilterTime::Cycles2 => 2,
            FilterTime::Cycles4 => 4,
            FilterTime::Cycles8 => 8,
            FilterTime::Cycles16 => 16,
            FilterTime::Cycles32 => 32,
            FilterTime::Cycles64 => 64,
            FilterTime::Cycles128 => 128,
            FilterTime::Cycles256 => 256,
            FilterTime::Cycles512 => 512,
            FilterTime::Cycles1024 => 1024,
            FilterTime::Cycles2048 => 2048,
            FilterTime::Cycles4096 => 4096,
        }
    }
}

/// 滤波时钟（VCx_CR1.FLTCLK，RM 19.4.3）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FilterClock {
    /// 内置 RC 振荡器，约 256kHz（编码 0）。
    Rc256k,
    /// 外设时钟 PCLK（编码 1）。
    Pclk,
}

impl FilterClock {
    const fn encode(self) -> bool {
        match self {
            FilterClock::Rc256k => false,
            FilterClock::Pclk => true,
        }
    }
}

/// 滤波模式（VCx_CR1.FLT_MODE，RM 19.4.3）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FilterMode {
    /// 普通滤波：输入翻转后须保持一定时间输出才翻转（编码 00）。
    Normal,
    /// 滤峰：输入为 1 须保持一定时间输出才置 1，输入为 0 立即置 0（编码 01）。
    Peak,
    /// 滤谷：输入为 0 须保持一定时间输出才置 0，输入为 1 立即置 1（编码 10）。
    Valley,
    /// 滤刺：输出紧随输入翻转，之后一段时间内忽略输入（编码 11）。
    Spike,
}

impl FilterMode {
    const fn encode(self) -> u8 {
        match self {
            FilterMode::Normal => 0,
            FilterMode::Peak => 1,
            FilterMode::Valley => 2,
            FilterMode::Spike => 3,
        }
    }
}

/// 数字滤波配置（VCx_CR1.FLTTIME/FLTCLK/FLT_MODE）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FilterConfig {
    /// 滤波时间；[`FilterTime::Disabled`] 表示关闭滤波，此时时钟与模式被忽略。
    pub time: FilterTime,
    /// 滤波时钟。
    pub clock: FilterClock,
    /// 滤波模式。
    pub mode: FilterMode,
}

/// P 端（`+`）输入（VCx_CR1.PSEL，RM 19.4.3）。
///
/// 外部通道引脚随比较器不同（见模块文档），使用前须把引脚配置为模拟
/// 端口（[`crate::gpio::Flex::set_as_analog`]）；封装未引出的通道不实现
/// 对应的 [`VcPin`]。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum InputP {
    /// 通道 0（VC0: PA00；VC1: PA01）。
    Ch0,
    /// 通道 1（VC0: PA02；VC1: PA03）。
    Ch1,
    /// 通道 2（VC0: PA08；VC1: PA10）。
    Ch2,
    /// 通道 3（VC0: PA15；VC1: PA12）。
    Ch3,
    /// 内置 64 阶电阻分压输出（见 [`DividerConfig`]）。
    Divider,
    /// 内核电压（VCORE）。
    Vcore,
}

impl InputP {
    const fn encode(self) -> u8 {
        match self {
            InputP::Ch0 => 0,
            InputP::Ch1 => 1,
            InputP::Ch2 => 2,
            InputP::Ch3 => 3,
            InputP::Divider => 4,
            InputP::Vcore => 5,
        }
    }
}

/// N 端（`-`）输入（VCx_CR1.NSEL，RM 19.4.3）：编码与引脚对应关系同
/// [`InputP`]。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum InputN {
    /// 通道 0（VC0: PA00；VC1: PA01）。
    Ch0,
    /// 通道 1（VC0: PA02；VC1: PA03）。
    Ch1,
    /// 通道 2（VC0: PA08；VC1: PA10）。
    Ch2,
    /// 通道 3（VC0: PA15；VC1: PA12）。
    Ch3,
    /// 内置 64 阶电阻分压输出（见 [`DividerConfig`]）。
    Divider,
    /// 内核电压（VCORE）。
    Vcore,
}

impl InputN {
    const fn encode(self) -> u8 {
        match self {
            InputN::Ch0 => 0,
            InputN::Ch1 => 1,
            InputN::Ch2 => 2,
            InputN::Ch3 => 3,
            InputN::Divider => 4,
            InputN::Vcore => 5,
        }
    }
}

/// 中断触发方式（VCx_CR1.FALLING/RISING/LEVEL，RM 19.4.3）。
///
/// 三个独立使能位，可按位组合（如上升沿 + 高电平）；SDK 的
/// `VC_INT_MD_*` 宏强制三选一，本驱动按 RM 开放组合。
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct InterruptMode {
    /// 输出下降沿触发（FALLING）。
    pub falling: bool,
    /// 输出上升沿触发（RISING）。
    pub rising: bool,
    /// 输出高电平触发（LEVEL）。
    pub high_level: bool,
}

/// 64 阶电阻分压配置（VCx_CR0.DIV/DIVEN，RM 19.4.2）。
///
/// 分压输出 = level/64 × AVCC，作为 P/N 端的 [`InputP::Divider`]/
/// [`InputN::Divider`] 输入。DIV/DIVEN 由 VC0/VC1 共用，驱动对两个
/// 通道寄存器同步写入。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DividerConfig {
    /// 分压使能（DIVEN）。
    pub enable: bool,
    /// 分压档位 0~63：0 = 0/64 AVCC，63 = 63/64 AVCC。
    pub level: u8,
}

/// 比较器输出极性（VCx_CR2.POL，RM 19.4.4）。
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub enum Polarity {
    /// 正端大于负端时 VCx_OUTP 为高（编码 0）。
    #[default]
    Normal,
    /// 正端大于负端时 VCx_OUTP 为低（编码 1）。
    Inverted,
}

impl Polarity {
    const fn encode(self) -> bool {
        match self {
            Polarity::Normal => false,
            Polarity::Inverted => true,
        }
    }
}

/// ATIM3 空白窗口源（VCx_CR2.BLANK，RM 19.4.4）。
///
/// BLANK 是 3 位掩码：bit0/1/2 分别选择 ATIM3 的 OCREF0B/1B/2B，
/// 可组合；全 0 表示无空白窗口。
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct BlankWindow {
    /// ATIM3 OCREF0B（位 0）。
    pub ocref0b: bool,
    /// ATIM3 OCREF1B（位 1）。
    pub ocref1b: bool,
    /// ATIM3 OCREF2B（位 2）。
    pub ocref2b: bool,
}

impl BlankWindow {
    /// 无空白窗口（复位默认）。
    pub const NONE: Self = Self {
        ocref0b: false,
        ocref1b: false,
        ocref2b: false,
    };

    const fn bits(self) -> u8 {
        (self.ocref0b as u8) | ((self.ocref1b as u8) << 1) | ((self.ocref2b as u8) << 2)
    }
}

/// VC 输出与联动配置（VCx_CR2，RM 19.4.4）。
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct OutputRouting {
    /// 输出极性。
    pub polarity: Polarity,
    /// 滤波后信号送 ATIM3 REFCLR（ATIM3CLR，位 4）。
    pub atim3_clear: bool,
    /// 滤波后信号送 ATIM3 刹车（ATIMBK，位 5）。
    pub atim3_brake: bool,
    /// 窗口比较：VCx_OUTW = VC0_OUTP XOR VC1_OUTP（WINDOW，位 6）。
    pub window: bool,
    /// ATIM3 空白窗口源（BLANK，位 10:8）。
    pub blank: BlankWindow,
}

impl OutputRouting {
    /// 不联动、正向极性（复位默认）。
    pub const NONE: Self = Self {
        polarity: Polarity::Normal,
        atim3_clear: false,
        atim3_brake: false,
        window: false,
        blank: BlankWindow::NONE,
    };
}

/// 比较器通道配置（[`VcChannel::configure`]）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChannelConfig {
    /// P 端输入。
    pub p_input: InputP,
    /// N 端输入。
    pub n_input: InputN,
    /// 偏置功耗档（影响响应速度）。
    pub bias: Bias,
    /// 迟滞。
    pub hysteresis: Hysteresis,
    /// 数字滤波：`None` 关闭，`Some` 使能并按配置选择时间/时钟/模式。
    pub filter: Option<FilterConfig>,
    /// 中断触发方式。
    pub interrupt: InterruptMode,
    /// 输出联动配置。
    pub routing: OutputRouting,
}

/// 比较器编号。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Channel {
    /// VC0（NVIC `VC0_IRQn`，中断号 26）。
    C0,
    /// VC1（NVIC `VC1_IRQn`，中断号 27）。
    C1,
}

impl Channel {
    const fn number(self) -> u8 {
        match self {
            Channel::C0 => 0,
            Channel::C1 => 1,
        }
    }
}

/// VC 驱动：分压器与两个比较器共用的外设壳。
///
/// 门控（PERI_CLKEN0.VC，位 17）在构造时开启，不可关闭（无 driver-level
/// 释放语义）。比较器对象由 [`Vc::channel`] 再借用取得。
pub struct Vc<'d> {
    /// 持有实例单例维持独占；寄存器访问经 PAC 全局常量。
    #[allow(dead_code)]
    peri: Peri<'d, VcPeri>,
}

impl<'d> Vc<'d> {
    /// 接管 VC、开启门控并写入分压器配置（VCx_CR0，RM 19.4.2）。
    ///
    /// # Panics
    ///
    /// `divider.level` 大于 63（见 [`set_divider`](Self::set_divider)）。
    pub fn new(peri: Peri<'d, VcPeri>, divider: DividerConfig) -> Self {
        let this = Self { peri };
        enable_peripheral(PeripheralGate::Vc, true);
        this.set_divider(divider);
        this
    }

    /// PAC 寄存器块。
    fn regs(&self) -> pac::vc_ddl_v2_3::Vc {
        pac::VC
    }

    /// 写 64 阶分压配置（VCx_CR0.DIV/DIVEN）。
    ///
    /// DIV/DIVEN 由 VC0/VC1 共用（RM 19.4.2），这里对两个 CR0 同步
    /// 读-改-写，保留各自的偏置/迟滞设置。先写 VC1_CR0 再写 VC0_CR0：
    /// 若两寄存器实际别名同一存储（共用位的硬件实现待验证），最后写入
    /// 的 VC0 值即为最终值，不会被 VC1 的旧回读覆盖。
    ///
    /// VC 使能期间修改分压后须等待 DAC 建立时间（DS 5.3.14 的
    /// `T_setup_DAC`，约 25us）再读取比较结果（RM 19.3.2/19.4.2 说明）。
    ///
    /// # Panics
    ///
    /// `divider.level` 大于 63。
    pub fn set_divider(&self, divider: DividerConfig) {
        assert!(divider.level < 64, "vc: 分压档位须为 0~63（RM 19.4.2）");
        let r = self.regs();
        r.vc1_cr0().modify(|w| {
            w.set_div(divider.level);
            w.set_div_en(divider.enable);
        });
        r.vc0_cr0().modify(|w| {
            w.set_div(divider.level);
            w.set_div_en(divider.enable);
        });
    }

    /// 再借用一个比较器对象。
    ///
    /// 返回的对象借用 `self`，借用期间不能再借第二个通道（借用检查器
    /// 保证同一实例同一时刻只有一个 `VcChannel`）。
    pub fn channel(&mut self, ch: Channel) -> VcChannel<'_> {
        VcChannel {
            vc: self,
            ch,
            _lifetime: core::marker::PhantomData,
        }
    }
}

/// VC 比较器通道（VC0/VC1）。
///
/// 由 [`Vc::channel`] 再借用取得，借用期间独占该通道的
/// VCx_CR0/CR1/CR2/SR。
pub struct VcChannel<'a> {
    vc: &'a Vc<'a>,
    ch: Channel,
    _lifetime: core::marker::PhantomData<&'a mut ()>,
}

impl VcChannel<'_> {
    fn regs(&self) -> pac::vc_ddl_v2_3::Vc {
        self.vc.regs()
    }

    /// 比较器编号（0/1）。
    pub fn number(&self) -> u8 {
        self.ch.number()
    }

    /// 全量配置本通道（VCx_CR0 偏置/迟滞 + VCx_CR1 + VCx_CR2）。
    ///
    /// VCx_CR1 按字段整字写入：通道保持关闭（EN = 0），模块级中断也使能
    /// 位 IE 也被清零，配置完成后用 [`enable`](Self::enable) /
    /// [`set_interrupt_enabled`](Self::set_interrupt_enabled) 重新启动；
    /// VCx_CR0 只改偏置/迟滞，保留分压位。P/N 端外部通道引脚须预先配置
    /// 为模拟端口（模块文档）。
    pub fn configure(&mut self, config: ChannelConfig) {
        let r = self.regs();
        match self.ch {
            Channel::C0 => r.vc0_cr0().modify(|w| {
                w.set_bias(config.bias.encode());
                w.set_hys(config.hysteresis.encode());
            }),
            Channel::C1 => r.vc1_cr0().modify(|w| {
                w.set_bias(config.bias.encode());
                w.set_hys(config.hysteresis.encode());
            }),
        }

        let filter = config.filter.unwrap_or(FilterConfig {
            time: FilterTime::Disabled,
            clock: FilterClock::Rc256k,
            mode: FilterMode::Normal,
        });
        let mut cr1 = pac::vc_ddl_v2_3::regs::Vc0Cr1::default();
        cr1.set_psel(config.p_input.encode());
        cr1.set_nsel(config.n_input.encode());
        cr1.set_flttime(filter.time.encode());
        cr1.set_fltclk(filter.clock.encode());
        cr1.set_flt_mode(filter.mode.encode());
        cr1.set_falling(config.interrupt.falling);
        cr1.set_rising(config.interrupt.rising);
        cr1.set_level(config.interrupt.high_level);
        cr1.set_ie(false);
        cr1.set_en(false);
        match self.ch {
            Channel::C0 => r
                .vc0_cr1()
                .write_value(pac::vc_ddl_v2_3::regs::Vc0Cr1(cr1.0)),
            Channel::C1 => r
                .vc1_cr1()
                .write_value(pac::vc_ddl_v2_3::regs::Vc1Cr1(cr1.0)),
        }

        self.set_output_routing(config.routing);
    }

    /// 使能比较器（VCx_CR1.EN = 1，RM 19.4.3）。
    ///
    /// 使能后需经过建立/响应时间输出才有效（时间由偏置档决定，
    /// RM 19.3.2；使用分压时还须等 DAC 稳定）。
    pub fn enable(&mut self) {
        self.modify_cr1(|w| w.set_en(true));
    }

    /// 关闭比较器（VCx_CR1.EN = 0）。
    pub fn disable(&mut self) {
        self.modify_cr1(|w| w.set_en(false));
    }

    /// 比较器是否使能（VCx_CR1.EN）。
    pub fn is_enabled(&self) -> bool {
        self.read_cr1().en()
    }

    /// 配置并使能数字滤波（FLTTIME/FLTCLK/FLT_MODE）。
    ///
    /// [`FilterTime::Disabled`] 等价于 [`disable_filter`](Self::disable_filter)。
    pub fn set_filter(&mut self, config: FilterConfig) {
        self.modify_cr1(|w| {
            w.set_flttime(config.time.encode());
            w.set_fltclk(config.clock.encode());
            w.set_flt_mode(config.mode.encode());
        });
    }

    /// 关闭数字滤波（FLTTIME = 0）。
    pub fn disable_filter(&mut self) {
        self.modify_cr1(|w| w.set_flttime(0));
    }

    /// 中断触发方式（VCx_CR1.FALLING/RISING/LEVEL）。
    pub fn set_interrupt_mode(&mut self, mode: InterruptMode) {
        self.modify_cr1(|w| {
            w.set_falling(mode.falling);
            w.set_rising(mode.rising);
            w.set_level(mode.high_level);
        });
    }

    /// 模块级中断使能（VCx_CR1.IE，RM 19.4.3）。
    ///
    /// NVIC 侧 VC0/VC1（中断号 26/27）绑定由中断框架统一处理，本函数只
    /// 操作模块级 IE。
    pub fn set_interrupt_enabled(&mut self, enable: bool) {
        self.modify_cr1(|w| w.set_ie(enable));
    }

    /// 写本通道输出/联动配置（VCx_CR2，RM 19.4.4）。
    ///
    /// 按字段读-改-写：POL/ATIM3CLR/ATIMBK/WINDOW/BLANK 全部由 `routing`
    /// 覆盖，保留位不动。输出引脚复用不在本寄存器，见
    /// [`enable_output_pin`](Self::enable_output_pin)。
    pub fn set_output_routing(&mut self, routing: OutputRouting) {
        let r = self.regs();
        match self.ch {
            Channel::C0 => r.vc0_cr2().modify(|w| {
                w.set_pol(routing.polarity.encode());
                w.set_atim3clr(routing.atim3_clear);
                w.set_atimbk(routing.atim3_brake);
                w.set_window(routing.window);
                w.set_blank(routing.blank.bits());
            }),
            Channel::C1 => r.vc1_cr2().modify(|w| {
                w.set_pol(routing.polarity.encode());
                w.set_atim3clr(routing.atim3_clear);
                w.set_atimbk(routing.atim3_brake);
                w.set_window(routing.window);
                w.set_blank(routing.blank.bits());
            }),
        }
    }

    /// 数字滤波后的输出电平（VCx_SR.FLTV，RM 19.4.5）。
    ///
    /// 未考虑 [`Polarity`]（POL 只影响 VCx_OUTP 输出信号，FLTV 为滤波后
    /// 比较结果）。VC 未使能或建立时间不足时读数无意义。
    pub fn output(&self) -> bool {
        match self.ch {
            Channel::C0 => self.regs().vc0_sr().read().fltv(),
            Channel::C1 => self.regs().vc1_sr().read().fltv(),
        }
    }

    /// 中断标志（VCx_SR.INTF）是否置位。
    pub fn is_pending(&self) -> bool {
        match self.ch {
            Channel::C0 => self.regs().vc0_sr().read().intf(),
            Channel::C1 => self.regs().vc1_sr().read().intf(),
        }
    }

    /// 清除中断标志：INTF 写 0 清除、写 1 无效（RM 19.4.5）。
    pub fn clear_pending(&mut self) {
        match self.ch {
            Channel::C0 => self.regs().vc0_sr().write(|w| w.set_intf(false)),
            Channel::C1 => self.regs().vc1_sr().write(|w| w.set_intf(false)),
        }
    }

    /// 写本通道的偏移微调值（VC_TRIM.TRIM0/TRIM1，RM 19.4.6）。
    ///
    /// 只取 `value` 的低 4 位（与 SDK 的掩码写一致，Flash 校准字节的高位
    /// 被忽略）。校准值由应用从 Flash 读出：被比较电压不高于 1/2 AVCC 时
    /// VC0 用 0x001007C0、VC1 用 0x001007C2；高于 1/2 AVCC 时 VC0 用
    /// 0x001007C1、VC1 用 0x001007C3。
    pub fn set_trim(&mut self, value: u8) {
        let value = value & 0x0F;
        let r = self.regs();
        match self.ch {
            Channel::C0 => r.vc_trim().modify(|w| w.set_trim0(value)),
            Channel::C1 => r.vc_trim().modify(|w| w.set_trim1(value)),
        }
    }

    /// 把引脚复用为对应通道的 VCx_OUT 输出（RM 19.4.4/DS 引脚复用表）。
    ///
    /// VC0_OUT：PA14（SEL 4，与 SWCLK 复用，复用前须经
    /// [`crate::clock::set_swd_pin_gpio`] 交还 GPIO）；VC1_OUT：PA15
    /// （SEL 4，仅 20 引脚封装）。输出为按 POL 配置后的信号，方向自动
    /// 设为输出、上下拉关闭。
    ///
    /// # Panics
    ///
    /// 引脚不属于本通道（[`VcOutPin::CHANNEL`] 与通道号不符）。
    pub fn enable_output_pin(&mut self, pin: Peri<'_, impl VcOutPin>) {
        assert_eq!(
            pin.channel(),
            self.ch.number(),
            "vc: 该引脚的 VCx_OUT 不属于本比较器通道"
        );
        // VCx_OUT 的电平由比较器硬件决定，输出锁存无意义，保持原值。
        crate::gpio::set_pin_af(
            pin.pin_id(),
            pin.sel(),
            false,
            crate::gpio::Pull::None,
            crate::gpio::OutputLevel::Keep,
        );
    }

    /// 读-改-写本通道的 VCx_CR1。
    ///
    /// VC0_CR1/VC1_CR1 字段集同构（RM 19.4.3）：VC1 侧借用其位值按
    /// Vc0Cr1 修改后整字写回。
    fn modify_cr1(&mut self, f: impl FnOnce(&mut pac::vc_ddl_v2_3::regs::Vc0Cr1)) {
        let r = self.regs();
        match self.ch {
            Channel::C0 => r.vc0_cr1().modify(|w| f(w)),
            Channel::C1 => {
                let mut w = pac::vc_ddl_v2_3::regs::Vc0Cr1(r.vc1_cr1().read().0);
                f(&mut w);
                r.vc1_cr1().write_value(pac::vc_ddl_v2_3::regs::Vc1Cr1(w.0));
            }
        }
    }

    /// 读本通道的 VCx_CR1。
    fn read_cr1(&self) -> pac::vc_ddl_v2_3::regs::Vc0Cr1 {
        let r = self.regs();
        match self.ch {
            Channel::C0 => r.vc0_cr1().read(),
            Channel::C1 => pac::vc_ddl_v2_3::regs::Vc0Cr1(r.vc1_cr1().read().0),
        }
    }
}

// ---------------------------------------------------------------------------
// 引脚映射（手写，出处：RM 19.4.3 与 DS Rev1.20 第 3 章引脚表）
// ---------------------------------------------------------------------------

/// VC 外部输入引脚能力：引脚到各比较器输入通道号的映射。
///
/// 映射出处：RM 19.4.3 PSEL/NSEL 位表与 DS Rev1.20 引脚表。P 端与 N 端
/// 共用同一通道号；`None` 表示该引脚未接入对应比较器。使用前引脚须经
/// [`crate::gpio::Flex::set_as_analog`] 配置为模拟端口。
pub trait VcPin: crate::gpio::Pin {
    /// 该引脚在 VC0 的输入通道号。
    const VC0: Option<u8>;
    /// 该引脚在 VC1 的输入通道号。
    const VC1: Option<u8>;
}

macro_rules! impl_vc_pin {
    ($pin:ident => $vc0:expr, $vc1:expr) => {
        impl VcPin for crate::peripherals::$pin {
            const VC0: Option<u8> = $vc0;
            const VC1: Option<u8> = $vc1;
        }
    };
}

impl_vc_pin!(PA00 => Some(0), None);
impl_vc_pin!(PA02 => Some(1), None);
impl_vc_pin!(PA03 => None, Some(1));
impl_vc_pin!(PA10 => None, Some(2));
impl_vc_pin!(PA12 => None, Some(3));
// VC0 CH2/CH3 的 PA08/PA15、VC1 CH0 的 PA01 仅 20 引脚封装引出。
#[cfg(feature = "hc32l021-20pin")]
impl_vc_pin!(PA01 => None, Some(0));
#[cfg(feature = "hc32l021-20pin")]
impl_vc_pin!(PA08 => Some(2), None);
#[cfg(feature = "hc32l021-20pin")]
impl_vc_pin!(PA15 => Some(3), None);

/// VCx_OUT 输出引脚能力：引脚单例到比较器通道与复用编码的映射。
///
/// 映射出处：DS Rev1.20 引脚复用表与 SDK `GPIO_PAxx_AF_VCx_OUT` 宏
/// （SEL = 4）。PA14 与 SWCLK 复用，PA15（VC1_OUT）仅 20 引脚封装。
pub trait VcOutPin: crate::gpio::Pin {
    /// 所属比较器通道（0/1）。
    const CHANNEL: u8;
    /// Pxy_SEL 复用编码。
    const SEL: u8;

    /// 所属比较器通道（方法形态，供驱动内部使用）。
    fn channel(&self) -> u8 {
        Self::CHANNEL
    }

    /// Pxy_SEL 复用编码（方法形态）。
    fn sel(&self) -> u8 {
        Self::SEL
    }
}

macro_rules! impl_vc_out_pin {
    ($pin:ident => $ch:literal, $sel:literal) => {
        impl VcOutPin for crate::peripherals::$pin {
            const CHANNEL: u8 = $ch;
            const SEL: u8 = $sel;
        }
    };
}

// VC0_OUT PA14（SEL 4），与 SWCLK 复用。
impl_vc_out_pin!(PA14 => 0, 4);
// VC1_OUT PA15（SEL 4），仅 20 引脚封装引出。
#[cfg(feature = "hc32l021-20pin")]
impl_vc_out_pin!(PA15 => 1, 4);
