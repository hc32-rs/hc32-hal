//! 模拟电压比较器 VC（HC32L110，VC `ddl_v2_1`，基址 0x4000_2400，RM 第
//! 22 章）。
//!
//! 片内两个通用电压比较器 VC0/VC1（中断号 26/27）：`+` 端输入高于 `-`
//! 端时输出高电平（RM 22.1）。特性：
//!
//! - 8 路外部输入（P 端/N 端共用引脚，见 [`VcPin`]）；
//! - N 端额外可选 64 阶电阻分压、内置温度传感器、ADC 参考电压、VCAP
//!   （LDO 输出）输入（RM 22.6.2 N_SEL）；
//! - 每路独立的迟滞（10/20/30mV）与偏置电流（300nA~20uA，偏置越大响应
//!   越快，RM 22.3/22.6.1）；
//! - 可选数字滤波（7us~28.8ms 八档，仅 FLTEN = 1 时生效，RM 22.4）；
//! - 输出可内部路由到 TIM0/1/2 与 LPTIMER 门控、PCA 捕获/外部时钟、
//!   Advanced Timer 捕获与刹车（VCx_OUT_CFG，RM 22.6.4/22.6.5），也可
//!   经引脚输出（见 [`VcOutPin`]，RM 表 6-2）；
//! - 中断触发方式为 FALLING/RISING/LEVEL 三个独立使能位（RM 22.6.2），
//!   SDK 强制三选一，本驱动按手册开放组合。
//!
//! 分压器：VC_CR.DIV 64 阶分压的 Vref 取 VCC，或 ADC_CR0.SREF 所选参考
//! （内部档来自 BGR）；分压来源电压须大于 1.8V（RM 22.1）。VC 的
//! 10uA/20uA 偏置档、温度传感器与 ADC 参考输入都依赖 BGR：使用前须使能
//! [`crate::bgr::Bgr`] 并等待稳定（RM 22.3/22.6.1 注，BGR 启动约 20~30us）。
//!
//! VC 与 LVD 共用 PERI_CLKEN.VC 门控（位 17，RM 3.5.8）；与 ADC/BGR 同
//! 属 analog_ctrl 地址段但门控位独立。

use crate::clock::{PeripheralGate, enable_peripheral};
use crate::pac;
use crate::peripheral::Peri;

/// 比较器迟滞（VC_CR.VCx_HYS_SEL，RM 22.6.1）。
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

/// 比较器偏置电流（VC_CR.VCx_BIAS_SEL，RM 22.6.1）：偏置越大响应越快。
///
/// `N10uA`/`N20uA` 档要求电源电压不小于 2.8V 且**手动使能 BGR**（RM
/// 22.6.1 注；BGR 启动约 20~30us 后比较器才能正常输出）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Bias {
    /// 300nA（编码 00），响应最慢、功耗最低。
    N300na,
    /// 1.2uA（编码 01）。
    N1u2,
    /// 10uA（编码 10），需 VCC ≥ 2.8V 且使能 BGR。
    N10uA,
    /// 20uA（编码 11），需 VCC ≥ 2.8V 且使能 BGR。
    N20uA,
}

impl Bias {
    const fn encode(self) -> u8 {
        match self {
            Bias::N300na => 0,
            Bias::N1u2 => 1,
            Bias::N10uA => 2,
            Bias::N20uA => 3,
        }
    }
}

/// 数字滤波时间（VCx_CR.DEBOUNCE_TIME，RM 22.6.2 位 11:9）。
///
/// 滤波时间仅在 FLTEN = 1 时生效；档位约为 7us 起、2 倍步进（RM 22.4）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FilterTime {
    /// 约 7us（编码 000）。
    Us7,
    /// 约 14us（编码 001）。
    Us14,
    /// 约 28us（编码 010）。
    Us28,
    /// 约 112us（编码 011）。
    Us112,
    /// 约 450us（编码 100）。
    Us450,
    /// 约 1.8ms（编码 101）。
    Ms1p8,
    /// 约 7.2ms（编码 110）。
    Ms7p2,
    /// 约 28.8ms（编码 111）。
    Ms28p8,
}

impl FilterTime {
    const fn encode(self) -> u8 {
        match self {
            FilterTime::Us7 => 0,
            FilterTime::Us14 => 1,
            FilterTime::Us28 => 2,
            FilterTime::Us112 => 3,
            FilterTime::Us450 => 4,
            FilterTime::Ms1p8 => 5,
            FilterTime::Ms7p2 => 6,
            FilterTime::Ms28p8 => 7,
        }
    }
}

/// P 端（`+`）输入（VCx_CR.P_SEL，RM 22.6.2 位 3:1）。
///
/// P 端只有 8 路外部输入；引脚对应见 [`VcPin`]，使用前须把引脚配置为
/// 模拟端口（[`crate::gpio::Flex::set_as_analog`]，PxADS = 1）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum InputP {
    /// 通道 0，P2.3。
    Ch0,
    /// 通道 1，P2.5。
    Ch1,
    /// 通道 2，P3.2（仅 20 引脚封装引出）。
    #[cfg(feature = "hc32l110-full-pins")]
    Ch2,
    /// 通道 3，P3.3（仅 20 引脚封装引出）。
    #[cfg(feature = "hc32l110-full-pins")]
    Ch3,
    /// 通道 4，P3.4（仅 20 引脚封装引出）。
    #[cfg(feature = "hc32l110-full-pins")]
    Ch4,
    /// 通道 5，P3.5。
    Ch5,
    /// 通道 6，P3.6。
    Ch6,
    /// 通道 7，P0.1。
    Ch7,
}

impl InputP {
    const fn encode(self) -> u8 {
        match self {
            InputP::Ch0 => 0,
            InputP::Ch1 => 1,
            #[cfg(feature = "hc32l110-full-pins")]
            InputP::Ch2 => 2,
            #[cfg(feature = "hc32l110-full-pins")]
            InputP::Ch3 => 3,
            #[cfg(feature = "hc32l110-full-pins")]
            InputP::Ch4 => 4,
            InputP::Ch5 => 5,
            InputP::Ch6 => 6,
            InputP::Ch7 => 7,
        }
    }
}

/// N 端（`-`）输入（VCx_CR.N_SEL，RM 22.6.2 位 7:4）。
///
/// 在 8 路外部输入之外还有 4 路内部输入；`DivOut` 使用 VC_CR 64 阶
/// 分压输出，`TempSensor`/`AdcReference` 依赖 BGR（见模块文档）。
/// 编码 1010 RM 标 Reserved（SDK 标为 BGR 1.2V，与手册不符，见差异台账），
/// 本驱动不开放。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum InputN {
    /// 通道 0，P2.3。
    Ch0,
    /// 通道 1，P2.5。
    Ch1,
    /// 通道 2，P3.2（仅 20 引脚封装引出）。
    #[cfg(feature = "hc32l110-full-pins")]
    Ch2,
    /// 通道 3，P3.3（仅 20 引脚封装引出）。
    #[cfg(feature = "hc32l110-full-pins")]
    Ch3,
    /// 通道 4，P3.4（仅 20 引脚封装引出）。
    #[cfg(feature = "hc32l110-full-pins")]
    Ch4,
    /// 通道 5，P3.5。
    Ch5,
    /// 通道 6，P3.6。
    Ch6,
    /// 通道 7，P0.1。
    Ch7,
    /// 64 阶电阻分压输出（编码 8）：(level+1)/64 × Vref，见
    /// [`DividerConfig`]。分压来源电压须大于 1.8V（RM 22.1）。
    DivOut,
    /// 内置温度传感器输出电压（编码 9，依赖 BGR 温度传感器使能）。
    TempSensor,
    /// ADC 模块的参考电压（编码 11，即 ADC_CR0.SREF 所选；内部档来自
    /// BGR，须使能并等待稳定）。
    AdcReference,
    /// VCAP 引脚电压（编码 12，LDO 内核供电输出，RM 22.6.2）。
    Vcap,
}

impl InputN {
    const fn encode(self) -> u8 {
        match self {
            InputN::Ch0 => 0,
            InputN::Ch1 => 1,
            #[cfg(feature = "hc32l110-full-pins")]
            InputN::Ch2 => 2,
            #[cfg(feature = "hc32l110-full-pins")]
            InputN::Ch3 => 3,
            #[cfg(feature = "hc32l110-full-pins")]
            InputN::Ch4 => 4,
            InputN::Ch5 => 5,
            InputN::Ch6 => 6,
            InputN::Ch7 => 7,
            InputN::DivOut => 8,
            InputN::TempSensor => 9,
            InputN::AdcReference => 11,
            InputN::Vcap => 12,
        }
    }
}

/// 中断触发方式（VCx_CR.FALLING/RISING/LEVEL，RM 22.6.2 位 12:14）。
///
/// 三个独立使能位，可按位组合（如上升沿 + 高电平）；SDK 的
/// `en_vc_irq_sel_t` 强制三选一，本驱动按 RM 开放组合。
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct InterruptMode {
    /// 输出下降沿触发（FALLING）。
    pub falling: bool,
    /// 输出上升沿触发（RISING）。
    pub rising: bool,
    /// 输出高电平触发（LEVEL）。
    pub high_level: bool,
}

/// 64 阶电阻分压配置（VC_CR.DIV/DIV_EN/REF2P5_SEL，RM 22.6.1 位 7:0）。
///
/// 分压输出 = (level+1)/64 × Vref，作为比较器 N 端输入
/// （[`InputN::DivOut`]）。Vref 取 VCC 或 ADC 参考；RM 22.1 要求分压
/// 来源电压大于 1.8V。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DividerConfig {
    /// 分压使能（DIV_EN）。
    pub enable: bool,
    /// 分压档位 0~63：0 = 1/64 Vref，63 = Vref。
    pub level: u8,
    /// 分压参考 Vref 选择（REF2P5_SEL）。
    pub reference: DividerReference,
}

/// 分压参考（VC_CR.REF2P5_SEL，RM 22.6.1 位 7）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DividerReference {
    /// VCC（编码 0）。
    Vcc,
    /// ADC_CR0.SREF 所选的参考电压（编码 1；内部 1.5V/2.5V 档来自
    /// BGR，须先使能并等待稳定）。
    AdcReference,
}

/// VC 输出内部路由（VCx_OUT_CFG，RM 22.6.4/22.6.5）。
///
/// 全部 16 位按 RM 定义建模；VC0 位 7 送 PCA CAP0、VC1 送 PCA CAP1，
/// 语义相同合为 [`pca_capture`](Self::pca_capture)。复位默认全 0（不
/// 路由）。输出信号均为数字滤波后的结果。
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct OutputRouting {
    /// 反向后送 TIM0/1/2 与 LPTIMER 门控（INV_Timer，位 0）。
    pub invert_timer_gate: bool,
    /// 送 TIM0 门控（位 1）。
    pub tim0_gate: bool,
    /// 送 TIM1 门控（位 2）。
    pub tim1_gate: bool,
    /// 送 TIM2 门控（位 3）。
    pub tim2_gate: bool,
    /// 送 LPTIMER 门控（位 4，RM 记 LPTIMG）。
    pub lptim_gate: bool,
    /// 送 LPTIMER 外部时钟（位 5）。
    pub lptim_ext_clk: bool,
    /// 反向后送 PCA（位 6）。
    pub invert_pca: bool,
    /// 送 PCA 捕获输入：VC0→CAP0、VC1→CAP1（位 7）。
    pub pca_capture: bool,
    /// 送 PCA 外部时钟 ECI（位 8）。
    pub pca_ext_clk: bool,
    /// 反向后送 Timer4 捕获（位 9）。
    pub invert_tim4: bool,
    /// 送 Timer4 捕获输入（位 10）。
    pub tim4: bool,
    /// 反向后送 Timer5 捕获（位 11）。
    pub invert_tim5: bool,
    /// 送 Timer5 捕获输入（位 12）。
    pub tim5: bool,
    /// 反向后送 Timer6 捕获（位 13）。
    pub invert_tim6: bool,
    /// 送 Timer6 捕获输入（位 14）。
    pub tim6: bool,
    /// 作为 Advanced Timer 刹车输入（位 15）。
    pub brake: bool,
}

impl OutputRouting {
    /// 不路由（复位默认）。
    pub const NONE: Self = Self {
        invert_timer_gate: false,
        tim0_gate: false,
        tim1_gate: false,
        tim2_gate: false,
        lptim_gate: false,
        lptim_ext_clk: false,
        invert_pca: false,
        pca_capture: false,
        pca_ext_clk: false,
        invert_tim4: false,
        tim4: false,
        invert_tim5: false,
        tim5: false,
        invert_tim6: false,
        tim6: false,
        brake: false,
    };

    const fn bits(self) -> u16 {
        (self.invert_timer_gate as u16)
            | ((self.tim0_gate as u16) << 1)
            | ((self.tim1_gate as u16) << 2)
            | ((self.tim2_gate as u16) << 3)
            | ((self.lptim_gate as u16) << 4)
            | ((self.lptim_ext_clk as u16) << 5)
            | ((self.invert_pca as u16) << 6)
            | ((self.pca_capture as u16) << 7)
            | ((self.pca_ext_clk as u16) << 8)
            | ((self.invert_tim4 as u16) << 9)
            | ((self.tim4 as u16) << 10)
            | ((self.invert_tim5 as u16) << 11)
            | ((self.tim5 as u16) << 12)
            | ((self.invert_tim6 as u16) << 13)
            | ((self.tim6 as u16) << 14)
            | ((self.brake as u16) << 15)
    }
}

/// 比较器通道配置（[`VcChannel::configure`]）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChannelConfig {
    /// P 端输入。
    pub p_input: InputP,
    /// N 端输入。
    pub n_input: InputN,
    /// 偏置电流（影响响应速度）。
    pub bias: Bias,
    /// 迟滞。
    pub hysteresis: Hysteresis,
    /// 数字滤波： `None` 关闭（FLTEN = 0），`Some` 使能并选时间档。
    pub filter: Option<FilterTime>,
    /// 中断触发方式。
    pub interrupt: InterruptMode,
    /// 输出内部路由。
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
/// 门控（PERI_CLKEN.VC，与 LVD 共用）在构造时开启，不可关闭（无
/// driver-level 释放语义）。比较器对象由 [`Vc::channel`] 再借用取得。
pub struct Vc<'d> {
    /// 持有实例单例维持独占；寄存器访问经 PAC 全局常量。
    #[allow(dead_code)]
    peri: Peri<'d, VcPeri>,
}

impl<'d> Vc<'d> {
    /// 接管 VC、开启门控并写入分压器配置（VC_CR，RM 22.6.1）。
    pub fn new(peri: Peri<'d, VcPeri>, divider: DividerConfig) -> Self {
        let this = Self { peri };
        enable_peripheral(PeripheralGate::Vc, true);
        this.set_divider(divider);
        this
    }

    /// PAC 寄存器块。
    fn regs(&self) -> pac::vc_ddl_v2_1::Vc {
        pac::VC
    }

    /// 写 64 阶分压配置（VC_CR.DIV/DIV_EN/REF2P5_SEL，RM 22.6.1 位 7:0）。
    ///
    /// 只动分压相关位，保留两路比较器的迟滞/偏置设置。
    ///
    /// # Panics
    ///
    /// `divider.level` 大于 63。
    pub fn set_divider(&self, divider: DividerConfig) {
        assert!(divider.level < 64, "vc: 分压档位须为 0~63（RM 22.6.1）");
        self.regs().cr().modify(|w| {
            w.set_div(divider.level);
            w.set_div_en(divider.enable);
            w.set_ref2p5_sel(matches!(divider.reference, DividerReference::AdcReference));
        });
    }

    /// 再借用一个比较器对象。同一比较器只能被借用一次（由调用方保证）。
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
/// 由 [`Vc::channel`] 再借用取得，借用期间独占该通道的 VCx_CR 与
/// VCx_OUT_CFG。
pub struct VcChannel<'a> {
    vc: &'a Vc<'a>,
    ch: Channel,
    _lifetime: core::marker::PhantomData<&'a mut ()>,
}

impl VcChannel<'_> {
    fn regs(&self) -> pac::vc_ddl_v2_1::Vc {
        self.vc.regs()
    }

    /// 比较器编号（0/1）。
    pub fn number(&self) -> u8 {
        self.ch.number()
    }

    /// 全量配置本通道（VCx_CR 整字写入 + VC_CR 迟滞/偏置 + OUT_CFG）。
    ///
    /// 按 RM 22.6.2 的复位语义整字写 VCx_CR（全部字段有定义），不保留旧
    /// 值；写入时通道保持关闭，配置完成后用 [`enable`](Self::enable)
    /// 启动。P/N 端外部通道引脚须预先配置为模拟端口（模块文档）。
    pub fn configure(&mut self, config: ChannelConfig) {
        // 迟滞/偏置在共用 VC_CR，按通道选字段读-改-写。
        let r = self.regs();
        r.cr().modify(|w| match self.ch {
            Channel::C0 => {
                w.set_vc0_hys_sel(config.hysteresis.encode());
                w.set_vc0_bias_sel(config.bias.encode());
            }
            Channel::C1 => {
                w.set_vc1_hys_sel(config.hysteresis.encode());
                w.set_vc1_bias_sel(config.bias.encode());
            }
        });
        // 组装 VCx_CR 位值（VC0/VC1 字段集同构，按 RM 22.6.2/22.6.3）。
        let mut cr = pac::vc_ddl_v2_1::regs::Vc0Cr::default();
        cr.set_en(false);
        cr.set_p_sel(config.p_input.encode());
        cr.set_n_sel(config.n_input.encode());
        match config.filter {
            Some(time) => {
                cr.set_flten(true);
                cr.set_debounce_time(time.encode());
            }
            None => cr.set_flten(false),
        }
        cr.set_falling(config.interrupt.falling);
        cr.set_rising(config.interrupt.rising);
        cr.set_level(config.interrupt.high_level);
        cr.set_ie(false);
        match self.ch {
            Channel::C0 => r.vc0_cr().write_value(pac::vc_ddl_v2_1::regs::Vc0Cr(cr.0)),
            Channel::C1 => r.vc1_cr().write_value(pac::vc_ddl_v2_1::regs::Vc1Cr(cr.0)),
        }
        self.set_output_routing(config.routing);
    }

    /// 使能比较器（VCx_CR.EN = 1，RM 22.6.2 位 0）。
    ///
    /// 使能后需经过建立/响应时间输出才有效（时间由偏置档决定，RM 22.3）；
    /// 涉及 BGR 的输入/偏置还须先等 BGR 稳定。
    pub fn enable(&mut self) {
        self.modify_cr(|w| w.set_en(true));
    }

    /// 关闭比较器（VCx_CR.EN = 0）。
    pub fn disable(&mut self) {
        self.modify_cr(|w| w.set_en(false));
    }

    /// 比较器是否使能（VCx_CR.EN）。
    pub fn is_enabled(&self) -> bool {
        self.read_cr().en()
    }

    /// 使能数字滤波（VCx_CR.FLTEN = 1），时间档保持原值。
    pub fn enable_filter(&mut self) {
        self.modify_cr(|w| w.set_flten(true));
    }

    /// 关闭数字滤波（VCx_CR.FLTEN = 0）。
    pub fn disable_filter(&mut self) {
        self.modify_cr(|w| w.set_flten(false));
    }

    /// 中断触发方式（VCx_CR.FALLING/RISING/LEVEL）。
    pub fn set_interrupt_mode(&mut self, mode: InterruptMode) {
        self.modify_cr(|w| {
            w.set_falling(mode.falling);
            w.set_rising(mode.rising);
            w.set_level(mode.high_level);
        });
    }

    /// 模块级中断使能（VCx_CR.IE，RM 22.6.2 位 15）。
    ///
    /// NVIC 侧 VC0/VC1（中断号 26/27）绑定由中断框架统一处理，本函数只
    /// 操作模块级 IE。
    pub fn set_interrupt_enabled(&mut self, enable: bool) {
        self.modify_cr(|w| w.set_ie(enable));
    }

    /// 写本通道输出路由（VCx_OUT_CFG 整字，RM 22.6.4/22.6.5）。
    ///
    /// 整字写入 16 个路由位，未列出的旧值不保留；输出引脚路由不在本
    /// 寄存器，见 [`enable_output_pin`](Self::enable_output_pin)。
    pub fn set_output_routing(&mut self, routing: OutputRouting) {
        let r = self.regs();
        match self.ch {
            Channel::C0 => r
                .vc0_out_cfg()
                .write_value(pac::vc_ddl_v2_1::regs::Vc0OutCfg(u32::from(routing.bits()))),
            Channel::C1 => r
                .vc1_out_cfg()
                .write_value(pac::vc_ddl_v2_1::regs::Vc1OutCfg(u32::from(routing.bits()))),
        }
    }

    /// 数字滤波后的输出电平（VC_IFR.VCx_Filter，RM 22.6.6）。
    ///
    /// `+` 端高于 `-` 端时为高（RM 22.1）。VC 未使能或建立时间不足时
    /// 读数无意义。
    pub fn output(&self) -> bool {
        let ifr = self.regs().ifr().read();
        match self.ch {
            Channel::C0 => ifr.vc0_filter(),
            Channel::C1 => ifr.vc1_filter(),
        }
    }

    /// 中断标志（VC_IFR.VCx_INTF）是否置位。
    pub fn is_pending(&self) -> bool {
        let ifr = self.regs().ifr().read();
        match self.ch {
            Channel::C0 => ifr.vc0_intf(),
            Channel::C1 => ifr.vc1_intf(),
        }
    }

    /// 清除中断标志：VC_IFR 标志位写 0 清除、写 1 无效（RM 22.6.6），
    /// 目标位写 0、其余位写 1 保持不动（FILTER 位为只读，写值被忽略）。
    pub fn clear_pending(&mut self) {
        self.regs().ifr().write(|w| match self.ch {
            Channel::C0 => {
                w.set_vc0_intf(false);
                w.set_vc1_intf(true);
            }
            Channel::C1 => {
                w.set_vc0_intf(true);
                w.set_vc1_intf(false);
            }
        });
    }

    /// 把引脚复用为对应通道的 VCx_OUT 输出（RM 表 6-2 复用编码）。
    ///
    /// VC0_OUT：P03（SEL 7，仅 20 引脚封装）、P31（SEL 4，与 SWCLK 复用，
    /// 复用前须经 SYSCTRL1.SWD_USE_IO 交还 GPIO，见 UART 驱动同注）；
    /// VC1_OUT：P24（SEL 7）、P32（SEL 4，仅 20 引脚封装）。输出为数字滤
    /// 波后的信号（RM 22.4），方向自动设为输出、上下拉关闭（SDK
    /// `Gpio_SetFunc_VCx_OUT_Pxy` 同序列）。
    ///
    /// 注意：SDK 宏复用 P24/P31 时会顺带清 CTRL1.HCLK_EN/PCLK_EN（时钟
    /// 输出与本复用互斥）；本驱动不清（复位为 0，仅当应用先使能过
    /// `clock::enable_hclk_output_p24`/`enable_pclk_output_p31` 才冲突，
    /// 与 UART 驱动复用 P24/P31 的现约定一致）。有冲突时先调用
    /// [`crate::clock::disable_hclk_output_p24`]/
    /// [`crate::clock::disable_pclk_output_p31`]。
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

    /// 读-改-写本通道的 VCx_CR。
    ///
    /// VC0_CR/VC1_CR 字段集同构（RM 22.6.2/22.6.3）：VC1 侧借用其位值
    /// 按 Vc0Cr 修改后整字写回。
    fn modify_cr(&mut self, f: impl FnOnce(&mut pac::vc_ddl_v2_1::regs::Vc0Cr)) {
        let r = self.regs();
        match self.ch {
            Channel::C0 => r.vc0_cr().modify(|w| f(w)),
            Channel::C1 => {
                let mut w = pac::vc_ddl_v2_1::regs::Vc0Cr(r.vc1_cr().read().0);
                f(&mut w);
                r.vc1_cr().write_value(pac::vc_ddl_v2_1::regs::Vc1Cr(w.0));
            }
        }
    }

    /// 读本通道的 VCx_CR。
    fn read_cr(&self) -> pac::vc_ddl_v2_1::regs::Vc0Cr {
        let r = self.regs();
        match self.ch {
            Channel::C0 => r.vc0_cr().read(),
            Channel::C1 => pac::vc_ddl_v2_1::regs::Vc0Cr(r.vc1_cr().read().0),
        }
    }
}

// ---------------------------------------------------------------------------
// 引脚映射（手写，出处：RM 22.6.2 与 RM 表 6-2/DS 第 4 章引脚表）
// ---------------------------------------------------------------------------

/// VC 外部输入引脚能力：引脚单例到 VCIN 通道号的映射。
///
/// 映射出处：RM 22.6.2 P_SEL/N_SEL 位表与 RM 表 6-2（两处一致）。VCINx
/// 通道在 P 端（[`InputP`]）与 N 端（[`InputN`]）共用同一引脚；使用前引脚
/// 须经 [`crate::gpio::Flex::set_as_analog`] 配置为模拟端口（PxADS = 1）。
pub trait VcPin: crate::gpio::Pin {
    /// VCIN 通道号（0~7）。
    const CHANNEL: u8;
}

macro_rules! impl_vc_pin {
    ($pin:ident => $ch:literal) => {
        impl VcPin for crate::peripherals::$pin {
            const CHANNEL: u8 = $ch;
        }
    };
}

impl_vc_pin!(P23 => 0);
impl_vc_pin!(P25 => 1);
// VCIN2 P3.2，仅 20 引脚封装引出。
#[cfg(feature = "hc32l110-full-pins")]
impl_vc_pin!(P32 => 2);
// VCIN3 P3.3，仅 20 引脚封装引出。
#[cfg(feature = "hc32l110-full-pins")]
impl_vc_pin!(P33 => 3);
// VCIN4 P3.4，仅 20 引脚封装引出。
#[cfg(feature = "hc32l110-full-pins")]
impl_vc_pin!(P34 => 4);
impl_vc_pin!(P35 => 5);
impl_vc_pin!(P36 => 6);
impl_vc_pin!(P01 => 7);

/// VCx_OUT 输出引脚能力：引脚单例到比较器通道与复用编码的映射。
///
/// 映射出处：RM 表 6-2 端口复用表与逐引脚 Px_SEL 描述（两处一致），DS
/// 第 4 章引脚表同。P31/P32 复用前注意 SWD 占用（见
/// [`VcChannel::enable_output_pin`]）。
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

// VC0_OUT P0.3（SEL 7），仅 20 引脚封装引出。
#[cfg(feature = "hc32l110-full-pins")]
impl_vc_out_pin!(P03 => 0, 7);
// VC0_OUT P3.1（SEL 4），与 SWCLK 复用。
impl_vc_out_pin!(P31 => 0, 4);
// VC1_OUT P2.4（SEL 7）。
impl_vc_out_pin!(P24 => 1, 7);
// VC1_OUT P3.2（SEL 4），仅 20 引脚封装引出。
#[cfg(feature = "hc32l110-full-pins")]
impl_vc_out_pin!(P32 => 1, 4);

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
    pub unsafe fn steal() -> Peri<'static, Self> {
        unsafe { Peri::new_unchecked(Self { _private: () }) }
    }
}
