//! 模数转换器 ADC（HC32L110，ADC `ddl_v4`，基址 0x4000_2400，RM 第 21 章）。
//!
//! 12 位 SAR ADC，11 路通道（AIN0~AIN8 引脚输入、1/3 VCC、内置温度传
//! 感器）与 4 种参考源（RM 21.1）。本驱动覆盖 RM 21.4~21.8 的全部转换
//! 模式与中断功能：
//!
//! - **单次转换**（RM 21.4，`CT = 0`）：[`Adc::read`] 选定通道启动一次
//!   转换，轮询 `START` 自动清零后读 `ADC_result`；
//! - **连续/扫描转换**（RM 21.5，`CT = 1`）：[`Adc::start_scan`] 按
//!   `ADC_CR2` 通道位图依次转换，`ADCCNT` 配置总次数（1~256），结果落
//!   在对应通道的 `ADC_result0~7`；
//! - **累加转换**（RM 21.6）：扫描时使能 `RACC_EN`，每次转换结果自动累
//!   加进 20 位 `ADC_result_acc`；
//! - **结果比较**（RM 21.7）：`ADC_HT`/`ADC_LT` 阈值与上/下/区间比较，
//!   命中置 `IFR` 对应标志；
//! - **外部自动触发**（RM 21.10.2）：`TRIGS0`/`TRIGS1` 选择片内外设中
//!   断源（上升沿）自动启动转换。
//!
//! 中断（RM 21.8）：四个标志（连续完成/区间/上阈值/下阈值）共用模块级
//!   `CR0.IE` 与 NVIC `ADC_IRQn`（中断号 24）；标志经 `ICLR` 写 0 清除。
//!   本驱动只操作模块级 IE 与标志，NVIC 绑定由中断框架统一接入。
//!
//! 引脚：外部通道引脚须配置为模拟端口（PxADS = 1，RM 21.4 Step1/2），
//! 例如 [`crate::gpio::Flex::set_as_analog`]。通道与引脚对应关系见
//! [`Channel`]；封装未引出的 AIN2/AIN3/AIN4（P32/P33/P34，16 引脚封装）
//! 按封装 feature 门控。
//!
//! 参考电压：内部 1.5V/2.5V 来自 BGR，**使用 ADC 前必须使能 BGR**（RM
//! 24.1 注 3），因此 [`Adc::new`] 要求持有 [`Bgr`]（外部参考/AVCC 亦然，
//! RM 为硬性表述）并检查其已使能。BGR 使能后约 20us 稳定，由应用等待。

use crate::bgr::Bgr;
use crate::clock::{PeripheralGate, clocks, enable_peripheral};
use crate::pac;
use crate::peripheral::Peri;
use crate::time::Hertz;

/// ADC 参考电压（ADC_CR0.SREF，RM 21.10.1 位 9:8）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Reference {
    /// 内部 1.5V（BGR 提供；VCC 1.8~5.5V，最高 200ksps，RM 21.3）。
    Internal1V5,
    /// 内部 2.5V（BGR 提供；VCC ≥ 2.8V，最高 200ksps，RM 21.3）。
    Internal2V5,
    /// 外部参考 ExRef 引脚 P3.6（编码 10；引脚须配置为模拟端口）。
    External,
    /// 电源电压 AVCC（编码 11；VCC ≥ 2.7V 时最高 1Msps，RM 21.3）。
    Avcc,
}

impl Reference {
    const fn encode(self) -> u8 {
        match self {
            Reference::Internal1V5 => 0,
            Reference::Internal2V5 => 1,
            Reference::External => 2,
            Reference::Avcc => 3,
        }
    }

    /// 参考电压标称值（mV）；外部参考取决于外部输入，返回 `None`。
    pub fn voltage_mv(self) -> Option<u32> {
        match self {
            Reference::Internal1V5 => Some(1500),
            Reference::Internal2V5 => Some(2500),
            Reference::External => None,
            Reference::Avcc => None,
        }
    }
}

/// ADC 时钟分频（ADC_CR0.CLKSEL，RM 21.10.1 位 3:2）：AdcClk = PCLK / N。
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

/// 采样周期（ADC_CR0.SAM，RM 21.10.1 位 12:11）。
///
/// 一次转换共需 `采样周期 + 16` 个 AdcClk（RM 21.3）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SampleTime {
    /// 4 个采样周期（编码 00），一次转换 20 AdcClk。
    Cycles4,
    /// 6 个采样周期（编码 01），一次转换 22 AdcClk。
    Cycles6,
    /// 8 个采样周期（编码 10），一次转换 24 AdcClk。
    Cycles8,
    /// 12 个采样周期（编码 11），一次转换 28 AdcClk。
    Cycles12,
}

impl SampleTime {
    const fn encode(self) -> u8 {
        match self {
            SampleTime::Cycles4 => 0,
            SampleTime::Cycles6 => 1,
            SampleTime::Cycles8 => 2,
            SampleTime::Cycles12 => 3,
        }
    }

    /// 一次完整转换所需 AdcClk 数（采样 + 16 个逐次比较周期，RM 21.3）。
    pub const fn conversion_clks(self) -> u32 {
        match self {
            SampleTime::Cycles4 => 20,
            SampleTime::Cycles6 => 22,
            SampleTime::Cycles8 => 24,
            SampleTime::Cycles12 => 28,
        }
    }
}

/// ADC 初始化配置（[`Adc::new`]）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Config {
    /// 参考电压（CR0.SREF）。内部档要求 BGR 已使能并稳定（见模块文档）。
    pub reference: Reference,
    /// AdcClk 分频（CR0.CLKSEL）。注意参考电压/VCC 对最高 AdcClk 的
    /// 限制（RM 21.3：内部参考 ≤ 4MHz，VCC ≥ 2.7V 时 ≤ 24MHz）。
    pub clock_div: ClockDiv,
    /// 采样周期（CR0.SAM）。
    pub sample_time: SampleTime,
    /// 输入信号放大器（CR0.BUFEN，RM 21.10.1 位 10）：高阻输入信号必须
    /// 打开；内部通道 [`Channel::VccDiv3`]/[`Channel::TempSensor`] 要求
    /// 必须为 `true`（RM 21.10.1 SEL 注）。
    pub input_buffer: bool,
}

impl Default for Config {
    /// 自选默认值：AVCC 参考、PCLK 不分频、8 采样周期、放大器关。
    ///
    /// 与 CR0 复位值一致（复位 0x13F0：SAM=10 即 8 采样周期、SREF=11
    /// 即 AVCC、CLKSEL=00，RM 21.10.1），但这里是驱动自选默认而非
    /// 复位对齐承诺。
    fn default() -> Self {
        Self {
            reference: Reference::Avcc,
            clock_div: ClockDiv::Div1,
            sample_time: SampleTime::Cycles8,
            input_buffer: false,
        }
    }
}

/// ADC 通道（ADC_CR0.SEL 单次 / ADC_CR2 扫描，RM 21.10.1/21.10.3）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Channel {
    /// AIN0，引脚 P2.4。
    Ain0,
    /// AIN1，引脚 P2.6。
    Ain1,
    /// AIN2，引脚 P3.2（仅 20 引脚封装引出）。
    #[cfg(feature = "hc32l110-full-pins")]
    Ain2,
    /// AIN3，引脚 P3.3（仅 20 引脚封装引出）。
    #[cfg(feature = "hc32l110-full-pins")]
    Ain3,
    /// AIN4，引脚 P3.4（仅 20 引脚封装引出）。
    #[cfg(feature = "hc32l110-full-pins")]
    Ain4,
    /// AIN5，引脚 P3.5。
    Ain5,
    /// AIN6，引脚 P3.6（与外部参考 ExRef 同引脚）。
    Ain6,
    /// AIN7，引脚 P0.1。
    Ain7,
    /// AIN8，引脚 P0.2。
    Ain8,
    /// 1/3 VCC 分压（编码 9，RM 21.10.1；BUFEN 必须为 1）。
    VccDiv3,
    /// 内置温度传感器输出（编码 10，RM 21.10.1/21.9；BUFEN 必须为 1，
    /// BGR 温度传感器须使能）。
    TempSensor,
}

impl Channel {
    /// SEL/通道编码（0~10；编码 11 RM 标 Reserved，不开放）。
    const fn encode(self) -> u8 {
        match self {
            Channel::Ain0 => 0,
            Channel::Ain1 => 1,
            #[cfg(feature = "hc32l110-full-pins")]
            Channel::Ain2 => 2,
            #[cfg(feature = "hc32l110-full-pins")]
            Channel::Ain3 => 3,
            #[cfg(feature = "hc32l110-full-pins")]
            Channel::Ain4 => 4,
            Channel::Ain5 => 5,
            Channel::Ain6 => 6,
            Channel::Ain7 => 7,
            Channel::Ain8 => 8,
            Channel::VccDiv3 => 9,
            Channel::TempSensor => 10,
        }
    }

    /// 是否为引脚外部通道（AIN0~AIN8）。
    pub const fn is_external(self) -> bool {
        !self.is_internal()
    }

    /// 是否为内部通道（要求 BUFEN = 1）。
    const fn is_internal(self) -> bool {
        matches!(self, Channel::VccDiv3 | Channel::TempSensor)
    }
}

/// 扫描转换通道位图（ADC_CR2 位 7:0，RM 21.10.3）。
///
/// 仅 AIN0~AIN7 可参与扫描：CR2 只有 CH0EN~CH7EN 八个通道使能位
/// （无 CH8EN），RM 21.5 也只定义 AIN0~AIN7 的扫描顺序（AIN8 虽有自己的
/// `ADC_result8` 结果寄存器，RM 21.10.12，但不在扫描范围内）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ScanChannels(u8);

impl ScanChannels {
    /// 空位图（不允许启动扫描，构造时 panic 于 `start_scan`）。
    pub const EMPTY: Self = Self(0);

    /// 单个通道（仅 AIN0~AIN7 可扫描）。
    ///
    /// # Panics
    ///
    /// `channel` 不是 AIN0~AIN7（CR2 无 CH8EN、内部通道 VccDiv3/
    /// TempSensor 不参与扫描，RM 21.10.3/21.5）。
    pub const fn one(ch: Channel) -> Self {
        assert!(
            ch.encode() < 8,
            "adc: 仅 AIN0~AIN7 可参与扫描（CR2 无 CH8EN，RM 21.10.3）"
        );
        Self(1u8 << ch.encode())
    }

    /// 两个位图的并集。
    pub const fn or(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// 原始位图。
    pub const fn bits(self) -> u8 {
        self.0
    }
}

/// 结果比较使能（ADC_CR1 位 14:12，RM 21.7/21.10.2）。
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct CompareConfig {
    /// 下阈值比较（LTCMP）：结果 ∈ [0, LT) 时 `LLT_INTF` 置位。
    pub low: bool,
    /// 上阈值比较（HTCMP）：结果 ∈ [HT, 4095] 时 `HHT_INTF` 置位。
    pub high: bool,
    /// 区间比较（REGCMP）：结果 ∈ [LT, HT) 时 `REG_INTF` 置位。
    pub window: bool,
}

/// 外部自动触发源（ADC_CR1.TRIGS0/TRIGS1，RM 21.10.2 位 9:0）。
///
/// 使用各中断标志位的**上升沿**触发；需要重复触发时应清除对应标志
/// （RM 21.10.2 注）。TIM4/5/6 触发还需在定时器侧选择可触发 ADC 的
/// 中断源。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Trigger {
    /// 禁用自动触发（编码 0）。
    Disable,
    /// Timer0 中断（编码 1）。
    Timer0,
    /// Timer1 中断（编码 2）。
    Timer1,
    /// Timer2 中断（编码 3）。
    Timer2,
    /// LPTimer 中断（编码 4）。
    Lptimer,
    /// Timer4 中断（编码 5）。
    Timer4,
    /// Timer5 中断（编码 6）。
    Timer5,
    /// Timer6 中断（编码 7）。
    Timer6,
    /// UART0 中断（编码 8）。
    Uart0,
    /// UART1 中断（编码 9）。
    Uart1,
    /// LPUART 中断（编码 10）。
    Lpuart,
    /// VC0 中断（编码 11）。
    Vc0,
    /// VC1 中断（编码 12）。
    Vc1,
    /// RTC 中断（编码 13）。
    Rtc,
    /// PCA 中断（编码 14）。
    Pca,
    /// SPI 中断（编码 15）。
    Spi,
    /// P01 中断（编码 16）。
    P01,
    /// P02 中断（编码 17）。
    P02,
    /// P03 中断（编码 18）。
    P03,
    /// P14 中断（编码 19）。
    P14,
    /// P15 中断（编码 20）。
    P15,
    /// P23 中断（编码 21）。
    P23,
    /// P24 中断（编码 22）。
    P24,
    /// P25 中断（编码 23）。
    P25,
    /// P26 中断（编码 24）。
    P26,
    /// P27 中断（编码 25）。
    P27,
    /// P31 中断（编码 26）。
    P31,
    /// P32 中断（编码 27）。
    P32,
    /// P33 中断（编码 28）。
    P33,
    /// P34 中断（编码 29）。
    P34,
    /// P35 中断（编码 30）。
    P35,
    /// P36 中断（编码 31）。
    P36,
}

impl Trigger {
    const fn encode(self) -> u8 {
        match self {
            Trigger::Disable => 0,
            Trigger::Timer0 => 1,
            Trigger::Timer1 => 2,
            Trigger::Timer2 => 3,
            Trigger::Lptimer => 4,
            Trigger::Timer4 => 5,
            Trigger::Timer5 => 6,
            Trigger::Timer6 => 7,
            Trigger::Uart0 => 8,
            Trigger::Uart1 => 9,
            Trigger::Lpuart => 10,
            Trigger::Vc0 => 11,
            Trigger::Vc1 => 12,
            Trigger::Rtc => 13,
            Trigger::Pca => 14,
            Trigger::Spi => 15,
            Trigger::P01 => 16,
            Trigger::P02 => 17,
            Trigger::P03 => 18,
            Trigger::P14 => 19,
            Trigger::P15 => 20,
            Trigger::P23 => 21,
            Trigger::P24 => 22,
            Trigger::P25 => 23,
            Trigger::P26 => 24,
            Trigger::P27 => 25,
            Trigger::P31 => 26,
            Trigger::P32 => 27,
            Trigger::P33 => 28,
            Trigger::P34 => 29,
            Trigger::P35 => 30,
            Trigger::P36 => 31,
        }
    }
}

/// TRIGS 槽位（ADC_CR1.TRIGS0 位 4:0 / TRIGS1 位 9:5）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TriggerSlot {
    /// TRIGS0（位 4:0）。
    Trig0,
    /// TRIGS1（位 9:5）。
    Trig1,
}

/// ADC 事件（ADC_IFR，RM 21.10.16；经 ICLR 写 0 清除）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Event {
    /// 连续转换完成（CONT_INTF）。
    ScanComplete,
    /// 结果位于区间 [LT, HT)（REG_INTF）。
    Window,
    /// 结果位于上阈值区 [HT, 4095]（HHT_INTF）。
    HighThreshold,
    /// 结果位于下阈值区 [0, LT)（LLT_INTF）。
    LowThreshold,
}

/// ADC_IFR 快照（RM 21.10.16）。
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Events {
    /// 连续转换完成（CONT_INTF）。
    pub scan_complete: bool,
    /// 结果位于区间 [LT, HT)（REG_INTF）。
    pub window: bool,
    /// 结果位于上阈值区 [HT, 4095]（HHT_INTF）。
    pub high_threshold: bool,
    /// 结果位于下阈值区 [0, LT)（LLT_INTF）。
    pub low_threshold: bool,
}

/// ADC 驱动。
pub struct Adc<'d> {
    /// 持有实例单例维持独占；寄存器访问经 PAC 全局常量。
    #[allow(dead_code)]
    peri: Peri<'d, AdcPeri>,
    config: Config,
}

impl<'d> Adc<'d> {
    /// 接管 ADC、使能模块（ADCEN）并写入基础配置。
    ///
    /// 按 RM 21.4 Step3/4 要求调用方先使能 BGR（`bgr.enable()`），本函数
    /// 检查 `bgr.is_enabled()`（RM 24.1 注 3：使用 ADC 必须使能 BGR，含
    /// 外部参考/AVCC 档）。BGR 使能后约 20us 稳定（见 [`crate::bgr`]），
    /// 稳定前启动的转换结果无效。
    ///
    /// 构造只写配置寄存器与 ADCEN，不启动转换；参考电压等效切换用
    /// [`set_reference`](Self::set_reference)。
    ///
    /// # Panics
    ///
    /// BGR 未使能。
    pub fn new(peri: Peri<'d, AdcPeri>, bgr: &Bgr, config: Config) -> Self {
        assert!(
            bgr.is_enabled(),
            "adc: 使用 ADC 前必须使能 BGR（BGR::enable，RM 24.1 注 3）"
        );
        enable_peripheral(PeripheralGate::Adc, true);
        let this = Self { peri, config };
        this.regs().cr0().write(|w| {
            w.set_adcen(true);
            w.set_start(false);
            w.set_clksel(config.clock_div.encode());
            w.set_sel(0);
            w.set_sref(config.reference.encode());
            w.set_bufen(config.input_buffer);
            w.set_sam(config.sample_time.encode());
            w.set_ie(false);
            w.set_staterst(false);
        });
        // CR1 复位值含 RACC_CLR=0（读出恒 0，写 0 清累加器）；这里显式
        // 写入无作用值 1，避免误清（RM 21.10.2 位 15，SDK Adc_DisableIrq
        // 注释同）。
        this.regs().cr1().write(|w| w.set_racc_clr(true));
        this.regs().cr2().write(|w| w.set_adccnt(0));
        this
    }

    /// PAC 寄存器块。
    fn regs(&self) -> pac::adc_ddl_v4::Adc {
        pac::ADC
    }

    /// 读-改-写 CR1，强制 RACC_CLR = 1（无作用），防止读出恒 0 的
    /// RACC_CLR 被误写 0 清掉累加器（RM 21.10.2 位 15）。
    fn modify_cr1(&self, f: impl FnOnce(&mut pac::adc_ddl_v4::regs::Cr1)) {
        self.regs().cr1().modify(|w| {
            f(w);
            w.set_racc_clr(true);
        });
    }

    /// 当前配置。
    pub fn config(&self) -> Config {
        self.config
    }

    /// AdcClk 频率（PCLK / 分频，RM 21.10.1 位 3:2）。
    pub fn clock(&self) -> Hertz {
        Hertz(clocks().pclk.0 / self.config.clock_div.divider())
    }

    /// 切换参考电压（CR0.SREF；SDK `Adc_SetVref`）。
    ///
    /// 内部档要求 BGR 已使能并稳定；切换后建议丢弃前几次转换结果
    /// （手册未说明稳定时间，差异台账登记）。
    pub fn set_reference(&mut self, reference: Reference) {
        self.regs().cr0().modify(|w| w.set_sref(reference.encode()));
        self.config.reference = reference;
    }

    /// 配置输入放大器（CR0.BUFEN）：高阻输入信号必须打开。
    pub fn set_input_buffer(&mut self, enable: bool) {
        self.regs().cr0().modify(|w| w.set_bufen(enable));
        self.config.input_buffer = enable;
    }

    // -----------------------------------------------------------------------
    // 单次转换（RM 21.4，CT = 0）
    // -----------------------------------------------------------------------

    /// 启动一次单次转换（RM 21.4 Step9/10：写 SEL、CT = 0、START = 1）。
    ///
    /// 不阻塞；完成时 START 自动清零（`is_busy`），结果经 [`result`]
    /// 读取。外部通道引脚须预先配置为模拟端口（模块文档）。
    ///
    /// [`result`]: Self::result
    pub fn start_single(&mut self, channel: Channel) {
        if channel.is_internal() {
            assert!(
                self.config.input_buffer,
                "adc: 内部通道 VccDiv3/TempSensor 要求 BUFEN = 1（RM 21.10.1 SEL 注）"
            );
        }
        // 经 modify_cr1 写 CT：RACC_CLR 读出恒 0，普通 modify 会误清累加器。
        self.modify_cr1(|w| w.set_ct(false));
        self.regs().cr0().modify(|w| {
            w.set_sel(channel.encode());
            w.set_start(true);
        });
    }

    /// 单次转换是否在进行（CR0.START，RM 21.4 Step11）。
    pub fn is_busy(&self) -> bool {
        self.regs().cr0().read().start()
    }

    /// 单次转换结果（ADC_result，RM 21.10.18）。
    pub fn result(&self) -> u16 {
        self.regs().result().read().result() as u16
    }

    /// 选定通道执行一次单次转换并返回结果。
    ///
    /// 阻塞轮询 START 清零（RM 21.4 Step11）。轮询带防御性迭代上限
    /// （按最长转换时间的余量放宽，手册未规定超时值）；超时返回 `None`
    /// （如 ADC 时钟源停振）。
    pub fn read(&mut self, channel: Channel) -> Option<u16> {
        self.start_single(channel);
        // 防御上限：一次转换 20~28 AdcClk；上限按 4MHz AdcClk 下
        // 1000 次转换的量级放宽。
        for _ in 0..100_000 {
            if !self.is_busy() {
                return Some(self.result());
            }
        }
        None
    }

    // -----------------------------------------------------------------------
    // 连续/扫描与累加转换（RM 21.5/21.6，CT = 1）
    // -----------------------------------------------------------------------

    /// 启动连续/扫描转换（RM 21.5 Step6~14）。
    ///
    /// `channels` 为参与扫描的 AIN0~AIN7 位图（[`ScanChannels`]），
    /// `count` 为总转换次数 1~256（ADCCNT 编码 count-1，RM 21.10.3）；
    /// `accumulate` 使能 RACC_EN，每次转换结果累加进
    /// [`accumulated`](Self::accumulated)。
    ///
    /// 启动前按 RM Step12/13/14：清除 CONT_INTF、按需清零累加器、
    /// StateRst 复位连续转换状态，最后 START = 1。完成时 CONT_INTF
    /// 置位（`events`），各通道结果经 [`scan_result`](Self::scan_result)
    /// 读取；AIN8 与内部通道（VccDiv3/TempSensor）不在扫描范围（CR2 无
    /// CH8EN，RM 21.10.3；RM 21.5 只定义 AIN0~AIN7），经
    /// [`ScanChannels::one`] 构造时即被拒绝。
    ///
    /// # Panics
    ///
    /// - `channels` 为空位图；
    /// - `count` 为 0 或大于 256。
    pub fn start_scan(&mut self, channels: ScanChannels, count: u16, accumulate: bool) {
        let mask = channels.bits();
        assert!(mask != 0, "adc: 扫描通道位图不能为空");
        assert!(
            count >= 1 && count <= 256,
            "adc: 扫描转换次数须为 1~256（RM 21.10.3）"
        );
        // 低 8 位通道使能与 ADCCNT 同字写入；寄存器无其他定义位。
        let mut cr2 = pac::adc_ddl_v4::regs::Cr2::default();
        cr2.set_adccnt((count - 1) as u8);
        cr2.0 = (cr2.0 & !0xFF) | u32::from(mask);
        self.regs().cr2().write_value(cr2);
        self.modify_cr1(|w| {
            w.set_ct(true);
            w.set_racc_en(accumulate);
        });
        if accumulate {
            self.clear_accumulator();
        }
        // RM 21.5 Step12：只清 CONT_INTF。ICLR 各位写 0 清除、写 1 无
        // 作用（RM 21.10.17），不能用整字默认 0 写，否则会把 REG/HHT/
        // LLT 三个标志一并清掉。
        self.clear_event(Event::ScanComplete);
        self.regs().cr0().modify(|w| {
            w.set_staterst(true);
            w.set_start(true);
        });
    }

    /// 扫描转换是否完成（IFR.CONT_INTF，RM 21.10.16）。
    pub fn is_scan_complete(&self) -> bool {
        self.regs().ifr().read().cont_intf()
    }

    /// 阻塞等待扫描完成（CONT_INTF 置位）。
    ///
    /// 轮询带防御性迭代上限（同 [`Self::read`] 的约定）；超时返回 `false`。
    pub fn block_scan_complete(&self) -> bool {
        for _ in 0..1_000_000 {
            if self.is_scan_complete() {
                return true;
            }
        }
        false
    }

    /// 扫描通道结果（ADC_result0~7，RM 21.10.4~21.10.11）。
    ///
    /// # Panics
    ///
    /// `channel` 不是 AIN0~AIN7（仅这八个通道有扫描结果寄存器；AIN8 的
    /// `ADC_result8` 更新条件手册未说明，不在扫描序列中）。
    pub fn scan_result(&self, channel: Channel) -> u16 {
        let r = self.regs();
        match channel {
            Channel::Ain0 => r.result0().read().result0() as u16,
            Channel::Ain1 => r.result1().read().result1() as u16,
            #[cfg(feature = "hc32l110-full-pins")]
            Channel::Ain2 => r.result2().read().result2() as u16,
            #[cfg(feature = "hc32l110-full-pins")]
            Channel::Ain3 => r.result3().read().result3() as u16,
            #[cfg(feature = "hc32l110-full-pins")]
            Channel::Ain4 => r.result4().read().result4() as u16,
            Channel::Ain5 => r.result5().read().result5() as u16,
            Channel::Ain6 => r.result6().read().result6() as u16,
            Channel::Ain7 => r.result7().read().result7() as u16,
            _ => panic!("adc: 仅 AIN0~AIN7 有扫描结果寄存器"),
        }
    }

    /// 停止连续/单次转换（CR0.START = 0，RM 21.10.1 位 1）。
    pub fn stop(&mut self) {
        self.regs().cr0().modify(|w| w.set_start(false));
    }

    /// 累加结果（ADC_result_acc，20 位，RM 21.10.13）。
    pub fn accumulated(&self) -> u32 {
        self.regs().result_acc().read().result_acc()
    }

    /// 清零累加结果（CR1.RACC_CLR 写 0，RM 21.10.2 位 15）。
    ///
    /// 只在需要中途清零时调用；[`Self::start_scan`] 在 `accumulate = true` 时
    /// 已自动清零。
    pub fn clear_accumulator(&mut self) {
        // 读出恒 0 的 RACC_CLR 保持 0 写回即清零，其他位按读值写回。
        self.regs().cr1().modify(|w| w.set_racc_clr(false));
    }

    // -----------------------------------------------------------------------
    // 结果比较（RM 21.7）
    // -----------------------------------------------------------------------

    /// 设置比较阈值（ADC_LT/ADC_HT，12 位，RM 21.10.14/21.10.15）。
    ///
    /// 比较区间定义：下阈值 [0, LT)、区间 [LT, HT)、上阈值 [HT, 4095]
    /// （RM 21.7）。
    pub fn set_window(&mut self, low: u16, high: u16) {
        assert!(low <= 0x0FFF && high <= 0x0FFF, "adc: 阈值为 12 位");
        // PAC 将 HT/LT 误标为只读（上游数据问题，见差异台账）；RM 两节
        // 位表均为 R/W，经寄存器指针旁路写入。
        let mut lt = pac::adc_ddl_v4::regs::Lt::default();
        lt.set_lt(low);
        let mut ht = pac::adc_ddl_v4::regs::Ht::default();
        ht.set_ht(high);
        unsafe {
            self.regs().lt().as_ptr().write_volatile(lt);
            self.regs().ht().as_ptr().write_volatile(ht);
        }
    }

    /// 使能结果比较（CR1.LTCMP/HTCMP/REGCMP，RM 21.10.2 位 14:12）。
    ///
    /// 命中时对应 IFR 标志置位；配合 [`Self::set_interrupt_enabled`] 产生中断。
    pub fn set_compare(&mut self, compare: CompareConfig) {
        self.modify_cr1(|w| {
            w.set_ltcmp(compare.low);
            w.set_htcmp(compare.high);
            w.set_regcmp(compare.window);
        });
    }

    // -----------------------------------------------------------------------
    // 外部自动触发（RM 21.10.2）
    // -----------------------------------------------------------------------

    /// 选择外部自动触发源（CR1.TRIGS0/TRIGS1）。
    pub fn set_trigger(&mut self, slot: TriggerSlot, source: Trigger) {
        self.modify_cr1(|w| match slot {
            TriggerSlot::Trig0 => w.set_trigs0(source.encode()),
            TriggerSlot::Trig1 => w.set_trigs1(source.encode()),
        });
    }

    // -----------------------------------------------------------------------
    // 中断（RM 21.8）
    // -----------------------------------------------------------------------

    /// 模块级中断使能（CR0.IE，RM 21.10.1 位 14）。
    ///
    /// 四个标志共用该使能位；NVIC 侧 ADC_IRQn（中断号 24）绑定由中断
    /// 框架统一处理，本函数只操作模块级 IE。
    pub fn set_interrupt_enabled(&mut self, enable: bool) {
        self.regs().cr0().modify(|w| w.set_ie(enable));
    }

    /// 读取未决事件（IFR，RM 21.10.16）。
    pub fn events(&self) -> Events {
        let ifr = self.regs().ifr().read();
        Events {
            scan_complete: ifr.cont_intf(),
            window: ifr.reg_intf(),
            high_threshold: ifr.hht_intf(),
            low_threshold: ifr.llt_intf(),
        }
    }

    /// 清除事件标志：ICLR 对应位写 0 清除、写 1 无作用（RM 21.10.17），
    /// 目标位写 0、其余位写 1 保持不动。
    pub fn clear_event(&mut self, event: Event) {
        self.regs().iclr().write(|w| {
            w.set_llt_intc(!matches!(event, Event::LowThreshold));
            w.set_hht_intc(!matches!(event, Event::HighThreshold));
            w.set_reg_intc(!matches!(event, Event::Window));
            w.set_cont_intc(!matches!(event, Event::ScanComplete));
        });
    }
}

// ---------------------------------------------------------------------------
// 温度换算与温度传感器校准值（RM 21.9）
// ---------------------------------------------------------------------------

/// 温度传感器 1.5V 参考校准值存放地址（RM 21.9，16 位，±5°C）。
pub const TS_TRIM_1V5_ADDR: usize = 0x0010_0C34;
/// 温度传感器 2.5V 参考校准值存放地址（RM 21.9，16 位，±5°C）。
pub const TS_TRIM_2V5_ADDR: usize = 0x0010_0C36;

/// 按 RM 21.9 公式把温度通道读数换算为环境温度（毫摄氏度）。
///
/// `temp = 25 + 0.0839 × Vref × (AdcValue − Trim)`；`vref_mv` 取当前
/// 参考电压标称毫伏（内部 1.5V/2.5V 时即 [`Reference::voltage_mv`]）。
/// 内部固定点计算，无浮点。
pub fn temperature_millicelsius(adc_value: u16, trim: u16, vref_mv: u32) -> i32 {
    let delta = i64::from(adc_value) - i64::from(trim);
    25_000 + (delta * 83_900 * i64::from(vref_mv) / 1_000_000) as i32
}

// ---------------------------------------------------------------------------
// 引脚映射（手写，出处：RM 21.10.1 与 RM 表 6-2/DS 引脚表）
// ---------------------------------------------------------------------------

/// ADC 外部输入引脚能力：引脚单例到 AIN 通道号的映射。
///
/// 映射出处：RM 21.10.1 SEL 位表与 RM 表 6-2（两处的引脚标注一致），
/// DS 第 4 章引脚表同。使用对应通道前，引脚须经
/// [`crate::gpio::Flex::set_as_analog`] 配置为模拟端口（PxADS = 1）。
pub trait AinPin: crate::gpio::Pin {
    /// AIN 通道号（0~8，对应 [`Channel::Ain0`]~[`Channel::Ain8`]）。
    const CHANNEL: u8;
}

macro_rules! impl_ain_pin {
    ($pin:ident => $ch:literal) => {
        impl AinPin for crate::peripherals::$pin {
            const CHANNEL: u8 = $ch;
        }
    };
}

impl_ain_pin!(P24 => 0);
impl_ain_pin!(P26 => 1);
// AIN2 P3.2，仅 20 引脚封装引出。
#[cfg(feature = "hc32l110-full-pins")]
impl_ain_pin!(P32 => 2);
// AIN3 P3.3，仅 20 引脚封装引出。
#[cfg(feature = "hc32l110-full-pins")]
impl_ain_pin!(P33 => 3);
// AIN4 P3.4，仅 20 引脚封装引出。
#[cfg(feature = "hc32l110-full-pins")]
impl_ain_pin!(P34 => 4);
impl_ain_pin!(P35 => 5);
impl_ain_pin!(P36 => 6);
impl_ain_pin!(P01 => 7);
impl_ain_pin!(P02 => 8);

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
    pub unsafe fn steal() -> Peri<'static, Self> {
        unsafe { Peri::new_unchecked(Self { _private: () }) }
    }
}
