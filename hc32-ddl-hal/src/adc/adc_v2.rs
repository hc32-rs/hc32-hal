//! ADC 寄存器后端与驱动：DDL v2 布局（HC32L021 的 `ADC` 实例）。
//!
//! 面向应用的概览在模块入口 `adc/mod.rs`。基址 0x4000_2400（RM 18.5.1）：
//!
//! | 偏移 | 寄存器 | 访问 | 说明 |
//! | --- | --- | --- | --- |
//! | 0x04 | `CR0` | RW | 使能、时钟分频、参考、偏置电流、中断与采样周期 |
//! | 0x40 | `SQR0` | RW | 转换槽 0~3 的通道选择 |
//! | 0x48 | `SQR1` | RW | 转换次数（实际为 `CNT` + 1） |
//! | 0x50~0x5C | `SQRRESULT0~3` | RO | 各槽转换结果（12 位） |
//! | 0xB0 | `IFR` | RO | 扫描完成标志 `SQRIF` |
//! | 0xB4 | `ICR` | WO | 写 0 清除 `SQRIF`，读出恒为 1 |
//! | 0xB8 | `EXTTRIGGER` | RW | 外部触发源选择（单选编码） |
//! | 0xC4 | `SQRSTART` | RW | 启动位 `START` |
//!
//! 寄存器语义要点（逐条对照 RM Rev1.20 第 18 章）：
//!
//! - `CR0` 复位值 0x0004_2000（RM 18.5.2，原始 PDF p.340 与 SVD 一致）：
//!   置位的是位 18 与位 13，按位表解码为 `SAM` = 0b0010（4 个采样周期）
//!   与 `IBSEL` = 0b10，`REF` = 0（AVCC）；没有保留位被置 1。保留位的
//!   读出值与写 0 的影响 RM 未说明，因此 `CR0` 只做读-改-写、不整字写。
//! - `SQRSTART.START`（RM 18.5.9）：写 1 启动，**禁止写 0**；SQR 扫描
//!   完成后硬件自动清 0；读出 0 = 空闲、1 = SQR 转换中；转换进行中写 1
//!   无效。
//! - `ICR.SQRIC`（RM 18.5.7）：写 0 清除标志、写 1 无效、读出恒为 1，
//!   只写，不做读-改-写。
//! - `EXTTRIGGER.EXT_TRIG_EN`（RM 18.5.8）：单选字段，8 个独热编码各
//!   选中一个触发源，其余取值「无任何选中」。

use core::time::Duration;

use super::{AdcPeri, AinPin, ClockDiv};
use crate::clock::{self, PeripheralGate, clocks};
use crate::pac;
use crate::pac::adc_ddl_v2::Adc as Regs;
use crate::peripheral::Peri;
use crate::time::{Hertz, PollTimeout};

// ---------------------------------------------------------------------------
// 配置
// ---------------------------------------------------------------------------

/// ADC 参考电压（`ADC_CR0.REF`，RM 18.5.2 位 9）。
///
/// [`Adc::new`] 总是显式写入该位，不依赖复位值。
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum Reference {
    /// AVCC 电压（编码 0，复位与 SDK `ADC_SqrStcInit` 的缺省一致）。
    #[default]
    Avcc,
    /// 外部参考电压 EXVREF 引脚 PA02（编码 1）。
    ///
    /// 允许范围 1.5V~AVCC（DS Rev1.20 表 5-25 `V_REF+`），模拟输入范围
    /// 0~Vref（RM 18.2）。使用前须把 PA02 配置为模拟端口（RM 18.4.1
    /// 步骤 2），此时该引脚不能再作 [`Channel::Ain1`] 输入。
    External,
}

impl Reference {
    const fn encode(self) -> bool {
        matches!(self, Reference::External)
    }
}

/// 采样周期（`ADC_CR0.SAM`，RM 18.5.2 位 20:17）。
///
/// 一次转换共需 `采样周期 + 12` 个 ADCCLK，即 14~139 个（RM 18.3.2）。
///
/// 外部输入阻抗决定最短采样时间：DS Rev1.20 给出 0.5 LSB 采样误差的
/// 判据 `T_S ≥ (R_AIN + R_ADC) × C_ADC × 13 × ln2` 与表 5-26 的对照
/// （`R_AIN` = 1.5 kΩ 时 135.2 ns）。规格内 `R_AIN` ≤ 1.5 kΩ（表 5-25
/// 注 4）且 ADC 时钟 ≤ 24 MHz 时所需采样时间不超过 4 个 ADCCLK，即
/// [`SampleTime::Cycles4`] 已覆盖；源阻抗超出规格时按上式加长。
///
/// 采样周期还决定采样速率 `f_S = f_ADCCLK ÷ (采样周期 + 12)`。DS
/// Rev1.20 表 5-25 规定 `f_S` 的下限为 0.02 Msps，即一次转换不超过
/// 50 µs：ADC 时钟须不低于 `20 kHz × (采样周期 + 12)`（例如
/// [`SampleTime::Cycles12`] 需 ≥ 0.48 MHz，[`SampleTime::Cycles127`]
/// 需 ≥ 2.78 MHz）。ADC 时钟与采样周期的组合不满足时，[`Adc::new`]
/// 与 [`Adc::set_sample_time`] 返回
/// [`ConfigError::SampleRateTooLow`]。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SampleTime {
    /// 2 个采样周期（编码 0b0000），一次转换 14 个 ADCCLK。
    Cycles2,
    /// 3 个采样周期（编码 0b0001），一次转换 15 个 ADCCLK。
    Cycles3,
    /// 4 个采样周期（编码 0b0010），一次转换 16 个 ADCCLK。
    Cycles4,
    /// 6 个采样周期（编码 0b0011），一次转换 18 个 ADCCLK。
    Cycles6,
    /// 8 个采样周期（编码 0b0100），一次转换 20 个 ADCCLK。
    Cycles8,
    /// 10 个采样周期（编码 0b0101），一次转换 22 个 ADCCLK。
    Cycles10,
    /// 12 个采样周期（编码 0b0110），一次转换 24 个 ADCCLK。
    Cycles12,
    /// 16 个采样周期（编码 0b0111），一次转换 28 个 ADCCLK。
    Cycles16,
    /// 20 个采样周期（编码 0b1000），一次转换 32 个 ADCCLK。
    Cycles20,
    /// 28 个采样周期（编码 0b1001），一次转换 40 个 ADCCLK。
    Cycles28,
    /// 36 个采样周期（编码 0b1010），一次转换 48 个 ADCCLK。
    Cycles36,
    /// 48 个采样周期（编码 0b1011），一次转换 60 个 ADCCLK。
    Cycles48,
    /// 64 个采样周期（编码 0b1100），一次转换 76 个 ADCCLK。
    Cycles64,
    /// 72 个采样周期（编码 0b1101），一次转换 84 个 ADCCLK。
    Cycles72,
    /// 96 个采样周期（编码 0b1110），一次转换 108 个 ADCCLK。
    Cycles96,
    /// 127 个采样周期（编码 0b1111），一次转换 139 个 ADCCLK。
    Cycles127,
}

impl SampleTime {
    /// `CR0.SAM` 编码。
    const fn encode(self) -> u8 {
        match self {
            SampleTime::Cycles2 => 0b0000,
            SampleTime::Cycles3 => 0b0001,
            SampleTime::Cycles4 => 0b0010,
            SampleTime::Cycles6 => 0b0011,
            SampleTime::Cycles8 => 0b0100,
            SampleTime::Cycles10 => 0b0101,
            SampleTime::Cycles12 => 0b0110,
            SampleTime::Cycles16 => 0b0111,
            SampleTime::Cycles20 => 0b1000,
            SampleTime::Cycles28 => 0b1001,
            SampleTime::Cycles36 => 0b1010,
            SampleTime::Cycles48 => 0b1011,
            SampleTime::Cycles64 => 0b1100,
            SampleTime::Cycles72 => 0b1101,
            SampleTime::Cycles96 => 0b1110,
            SampleTime::Cycles127 => 0b1111,
        }
    }

    /// 采样周期数（ADCCLK 个数）。
    pub const fn cycles(self) -> u32 {
        match self {
            SampleTime::Cycles2 => 2,
            SampleTime::Cycles3 => 3,
            SampleTime::Cycles4 => 4,
            SampleTime::Cycles6 => 6,
            SampleTime::Cycles8 => 8,
            SampleTime::Cycles10 => 10,
            SampleTime::Cycles12 => 12,
            SampleTime::Cycles16 => 16,
            SampleTime::Cycles20 => 20,
            SampleTime::Cycles28 => 28,
            SampleTime::Cycles36 => 36,
            SampleTime::Cycles48 => 48,
            SampleTime::Cycles64 => 64,
            SampleTime::Cycles72 => 72,
            SampleTime::Cycles96 => 96,
            SampleTime::Cycles127 => 127,
        }
    }

    /// 一次完整转换所需 ADCCLK 数（采样 + 12 个逐次比较周期，RM 18.3.2）。
    pub const fn conversion_clks(self) -> u32 {
        self.cycles() + 12
    }
}

/// IBAS 偏置电流（`ADC_CR0.IBSEL`，RM 18.5.2 位 13:12）。
///
/// 其余两个编码 RM 标「禁止设置」，不开放。
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum BiasCurrent {
    /// 最小功耗（编码 0b00，RM 推荐值，SDK `ADC_SqrStcInit` 的缺省）。
    #[default]
    Lowest,
    /// 较小功耗（编码 0b10，`CR0` 的复位默认）。
    Low,
}

impl BiasCurrent {
    const fn encode(self) -> u8 {
        match self {
            BiasCurrent::Lowest => 0b00,
            BiasCurrent::Low => 0b10,
        }
    }
}

/// ADC 初始化配置（[`Adc::new`]）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Config {
    /// 参考电压（`CR0.REF`）。
    pub reference: Reference,
    /// ADC 时钟分频（`CR0.CLKDIV`）：ADC 时钟 = PCLK / N，本系列的
    /// PCLK 等于 HCLK（RM 6.1）。
    ///
    /// 构造时校验三条约束，不满足返回 [`ConfigError`] 且不改动硬件：
    /// RM 18.5.2 CLKDIV 注「HCLK 所选择的系统时钟分频大于 1 分频时，
    /// CLKDIV 的分频必须大于 1 分频」；DS Rev1.20 表 5-25 的 ADC 时钟
    /// 范围 0.3~24 MHz；同表的采样率下限 0.02 Msps（与
    /// [`sample_time`](Self::sample_time) 的组合，见 [`SampleTime`]）。
    ///
    /// 24 MHz 是 AVCC ≥ 2.7V 的上限；AVCC 为 2.4~2.7V 时上限 8 MHz，
    /// 1.8~2.4V 时上限 4 MHz。HAL 不知道 AVCC，这两档由应用保证。
    pub clock_div: ClockDiv,
    /// 采样周期（`CR0.SAM`）。
    pub sample_time: SampleTime,
    /// IBAS 偏置电流（`CR0.IBSEL`）。
    pub bias_current: BiasCurrent,
    /// 阻塞等待扫描完成的超时上限。
    ///
    /// 超时按轮询次数估算（见 `crate::time` 的说明），不是精确墙钟
    /// 时间。按 DS 表 5-25 的采样率下限，一次转换不超过 50 µs，一个
    /// 序列最长 4 次即 200 µs，默认 100 ms 足够。
    pub timeout: Duration,
}

impl Default for Config {
    /// 与 SDK `ADC_SqrStcInit` 的缺省一致：AVCC 参考、PCLK 不分频、
    /// 4 个采样周期（DS 表 5-25 `T_S` 典型值）、最小功耗。
    ///
    /// `ADC_CR0` 的复位值 0x0004_2000 与此相同，仅 `IBSEL` 例外（复位
    /// 为 0b10「较小功耗」，本缺省取 RM 的推荐值 0b00）；[`Adc::new`]
    /// 显式写入全部配置字段，不依赖复位值。
    ///
    /// PCLK 高于 24 MHz 或 HCLK 经分频得到时，不分频会被构造拒绝，
    /// 需显式选择更大的分频（见 [`ConfigError`]）。
    fn default() -> Self {
        Self {
            reference: Reference::Avcc,
            clock_div: ClockDiv::Div1,
            sample_time: SampleTime::Cycles4,
            bias_current: BiasCurrent::Lowest,
            timeout: Duration::from_millis(100),
        }
    }
}

/// 构造期配置错误。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ConfigError {
    /// ADC 时钟超出 0.3~24 MHz（DS Rev1.20 表 5-25 `f_ADCCLK`）。
    ///
    /// 上限 24 MHz 对应 AVCC ≥ 2.7V；更低供电时上限为 8 MHz 或 4 MHz，
    /// 由应用按 [`Config::clock_div`] 的说明自行保证。
    ClockOutOfRange,
    /// HCLK 经 `SYSCTRL0.HCLK_PRS` 分频得到时，ADC 时钟分频必须大于
    /// 1 分频（RM 18.5.2 CLKDIV 注）。
    ClockDivRequired,
    /// ADC 时钟与采样周期的组合使采样率低于 0.02 Msps，即一次转换
    /// 超过 50 µs（DS Rev1.20 表 5-25 `f_S` 的下限）。
    ///
    /// 见 [`SampleTime`] 的说明：ADC 时钟须不低于 `20 kHz × (采样周期
    /// + 12)`，需加大 ADC 时钟或缩短采样周期。
    SampleRateTooLow,
}

// ---------------------------------------------------------------------------
// 通道与序列
// ---------------------------------------------------------------------------

/// ADC 输入通道（`ADC_SQR0.CHxMUX`，RM 18.5.3）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Channel {
    /// AIN0，引脚 PA00。
    Ain0,
    /// AIN1，引脚 PA02（与外部参考 EXVREF 同引脚）。
    Ain1,
    /// AIN2，引脚 PA03。
    Ain2,
    /// AIN3，引脚 PA05（仅 20 引脚封装引出）。
    #[cfg(feature = "hc32l021-20pin")]
    Ain3,
    /// AIN4，引脚 PA09。
    Ain4,
    /// AIN5，引脚 PA10。
    Ain5,
    /// AIN6，引脚 PA11（与 EXTH_IN 复用，作外部时钟输入时不可用）。
    Ain6,
    /// AIN7，引脚 PA12。
    Ain7,
    /// VCAP：内核 LDO 输出，标称 1.6V（1.52~1.68V，DS Rev1.20 表 5-4）。
    Vcap,
    /// AVCC/3 分压（精度 ±3%，DS Rev1.20 表 5-25 `DEV_AVCC/3`）。
    AvccDiv3,
}

impl Channel {
    /// `CHxMUX` 编码（0~9）；其余编码 RM 标「禁止设置」，不开放。
    const fn encode(self) -> u8 {
        match self {
            Channel::Ain0 => 0,
            Channel::Ain1 => 1,
            Channel::Ain2 => 2,
            #[cfg(feature = "hc32l021-20pin")]
            Channel::Ain3 => 3,
            Channel::Ain4 => 4,
            Channel::Ain5 => 5,
            Channel::Ain6 => 6,
            Channel::Ain7 => 7,
            Channel::Vcap => 8,
            Channel::AvccDiv3 => 9,
        }
    }

    /// 对应的引脚名；内部通道返回 `None`。
    pub const fn pin(self) -> Option<&'static str> {
        match self {
            Channel::Ain0 => Some("PA00"),
            Channel::Ain1 => Some("PA02"),
            Channel::Ain2 => Some("PA03"),
            #[cfg(feature = "hc32l021-20pin")]
            Channel::Ain3 => Some("PA05"),
            Channel::Ain4 => Some("PA09"),
            Channel::Ain5 => Some("PA10"),
            Channel::Ain6 => Some("PA11"),
            Channel::Ain7 => Some("PA12"),
            Channel::Vcap | Channel::AvccDiv3 => None,
        }
    }

    /// 是否为引脚外部通道（AIN0~AIN7）。
    ///
    /// 外部通道的引脚须先配置为模拟端口（RM 18.4.1 步骤 1），例如
    /// [`crate::gpio::Flex::set_as_analog`]。
    pub const fn is_external(self) -> bool {
        self.pin().is_some()
    }

    /// 是否为内部通道（VCAP、AVCC/3）。
    pub const fn is_internal(self) -> bool {
        self.pin().is_none()
    }
}

/// SQR 扫描序列：`N` 个转换槽（1~4），每个槽任选一路 [`Channel`]。
///
/// 槽号即结果寄存器的序号：槽 `x` 的结果落在 `ADC_SQRRESULTx`
/// （RM 18.3.3）。启动后先转换最高号槽：`SQR1.CNT = N - 1`，RM 18.3.3
/// 的示例中 `START` 置 1 后依次转换通道 3~0，因此槽 0 的采样时刻最晚。
///
/// 同一通道可以出现在多个槽里。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Sequence<const N: usize> {
    channels: [Channel; N],
}

impl<const N: usize> Sequence<N> {
    /// 按槽 0~N-1 的顺序给出各槽通道。
    ///
    /// # Panics
    ///
    /// `N` 不在 1~4：RM 18.5.4 的 `CNT` 最大有效配置为 3，即 4 次转换。
    /// 常量上下文中直接编译报错。
    pub const fn new(channels: [Channel; N]) -> Self {
        assert!(
            N >= 1 && N <= 4,
            "adc: SQR 扫描序列须为 1~4 个转换槽（RM 18.5.4）"
        );
        Self { channels }
    }

    /// 转换次数，即槽数（1~4）。
    pub const fn len(&self) -> usize {
        N
    }

    /// 各槽通道，下标即槽号。
    pub const fn channels(&self) -> &[Channel; N] {
        &self.channels
    }
}

macro_rules! sequence_of {
    ($len:literal, $doc:literal, $name:ident ($($arg:ident),+)) => {
        impl Sequence<$len> {
            #[doc = $doc]
            pub const fn $name($($arg: Channel),+) -> Self {
                Self::new([$($arg),+])
            }
        }
    };
}

sequence_of!(1, "单个通道的序列。", one(first));
sequence_of!(2, "两个槽的序列。", two(first, second));
sequence_of!(3, "三个槽的序列。", three(first, second, third));
sequence_of!(4, "四个槽的序列。", four(first, second, third, fourth));

/// 外部触发源（`ADC_EXTTRIGGER.EXT_TRIG_EN`，RM 18.5.8）。
///
/// 这是**单选**字段：8 个独热编码各选中一个触发源，其余取值「无任何
/// 选中」。选中后每次触发事件启动一次当前序列的扫描（RM 18.3.3）。
///
/// 各触发源的前置配置（RM 18.5.8 说明）：
///
/// - CTIM0/CTIM1（GTIM）：在定时器侧使能「触发 ADC」——计数溢出经
///   `GTIM_IER.OVTRAD`、CH0 比较捕获经 `GTIM_IER.C0TRAD`（RM 11.3.2.9）；
/// - ATIM3：更新事件经 `ADTR.UEVE` 与 `ADTR.ADTE`，或各通道比较匹配
///   经 `ADTR.CMA0E`~`CMA2E`/`CMB0E`~`CMB2E`（RM 12.3.9）；RM 注明
///   不需要使能定时器中断；
/// - CTRIM_TOG：RM 注明不需要使能中断，见 RM 第 10 章 CTRIM 的
///   「低功耗定时器模式」；
/// - LPUART0、VC0、PA03、PA07：取**各中断标志位的上升沿**触发。需要
///   重复触发时要清除相应中断标志；不需要进入中断服务程序时，不要
///   使能该中断的 NVIC。
///
/// 以上定时器、引脚中断等触发源自身的配置由应用或对应驱动完成。
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum Trigger {
    /// 不选择触发源（编码 0，复位默认）。
    #[default]
    None,
    /// CTIM0 ADC 触发源上升沿（编码 0b0001）。
    Ctim0,
    /// CTIM1 ADC 触发源上升沿（编码 0b0010）。
    Ctim1,
    /// ATIM3 ADC 触发源上升沿（编码 0b0011）。
    Atim3,
    /// CTRIM_TOG 上升沿（编码 0b0100）。
    CtrimTog,
    /// LPUART0 中断请求（编码 0b0101）。
    Lpuart0,
    /// VC0 中断请求（编码 0b0110）。
    Vc0,
    /// PA03 中断请求（编码 0b0111）。
    Pa03,
    /// PA07 中断请求（编码 0b1000）。
    Pa07,
}

impl Trigger {
    /// `EXT_TRIG_EN` 编码。
    const fn encode(self) -> u8 {
        match self {
            Trigger::None => 0,
            Trigger::Ctim0 => 0b0001,
            Trigger::Ctim1 => 0b0010,
            Trigger::Atim3 => 0b0011,
            Trigger::CtrimTog => 0b0100,
            Trigger::Lpuart0 => 0b0101,
            Trigger::Vc0 => 0b0110,
            Trigger::Pa03 => 0b0111,
            Trigger::Pa07 => 0b1000,
        }
    }

    /// 从 `EXT_TRIG_EN` 编码还原；8 个独热编码之外的取值按 RM 归为
    /// [`Trigger::None`]。
    pub const fn decode(raw: u8) -> Self {
        match raw {
            0b0001 => Trigger::Ctim0,
            0b0010 => Trigger::Ctim1,
            0b0011 => Trigger::Atim3,
            0b0100 => Trigger::CtrimTog,
            0b0101 => Trigger::Lpuart0,
            0b0110 => Trigger::Vc0,
            0b0111 => Trigger::Pa03,
            0b1000 => Trigger::Pa07,
            _ => Trigger::None,
        }
    }
}

// ---------------------------------------------------------------------------
// 错误
// ---------------------------------------------------------------------------

/// 转换等待错误。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Error {
    /// 等待扫描完成超时（如 ADC 时钟被关掉或触发源不再到来）。
    Timeout,
}

// ---------------------------------------------------------------------------
// 驱动
// ---------------------------------------------------------------------------

/// HC32L021 的 ADC 驱动（`adc/ddl_v2`）。
///
/// # 用法
///
/// 通道引脚先配置为模拟端口（RM 18.4.1 步骤 1），再用 [`Sequence`]
/// 描述要转换的通道，阻塞读取：
///
/// ```no_run
/// use hc32_ddl_hal::adc::{Adc, Channel, Config, Sequence};
/// use hc32_ddl_hal::gpio::Flex;
///
/// let p = hc32_ddl_hal::init(hc32_ddl_hal::Config::default());
/// let mut pa03 = Flex::new(p.PA03);
/// pa03.set_as_analog();
///
/// let mut adc = Adc::new(p.ADC, Config::default()).unwrap();
/// // 槽 0 测 PA03（AIN2），槽 1 测 AVCC/3；下标即槽号。
/// let [v_ain2, v_avcc3] = adc
///     .blocking_read(&Sequence::new([Channel::Ain2, Channel::AvccDiv3]))
///     .unwrap();
/// ```
///
/// 外部触发（RM 18.4.2）：先 [`configure_sequence`](Self::configure_sequence)，
/// 再 [`set_trigger`](Self::set_trigger)（内部按手册步骤置 `CR0.IE`、
/// 清完成标志、写触发源）；每次触发启动一次当前序列，完成后标志置位，
/// 由轮询或中断读取结果。重复触发时每次读完结果后调用
/// [`clear_complete`](Self::clear_complete)（RM 18.4.2 步骤 11/14）。
///
/// 中断（RM 18.3.5）：完成标志 `IFR.SQRIF` 配合模块级使能
/// [`set_interrupt_enabled`](Self::set_interrupt_enabled)。NVIC 向量
/// `ADC`（中断号 24）的使能与绑定由应用完成，本驱动只操作模块级
/// 寄存器。
///
/// 释放时不会自动关闭 ADC 模块；不再使用时调用
/// [`disable`](Self::disable)。
pub struct Adc<'d> {
    /// 持有实例单例维持独占；寄存器访问经 PAC 全局常量。
    #[allow(dead_code)]
    peri: Peri<'d, AdcPeri>,
    config: Config,
    /// 当前序列的转换次数（1~4），即 `SQR1.CNT + 1`。
    sequence_len: usize,
}

impl<'d> Adc<'d> {
    /// 接管 ADC、使能模块并写入配置。
    ///
    /// 顺序按 RM 18.4.1 步骤 3~6：打开门控 `PERI_CLKEN0.ADC`（RM 6.6.9
    /// 位 16，复位为关）→ `CR0.EN = 1` → 等待启动时间 `T_ADCSTART`
    /// （最大 10 µs，DS Rev1.20 表 5-25）→ 写 `REF`/`SAM`/`CLKDIV`/
    /// `IBSEL`。
    ///
    /// 构造后 ADC 处于确定的空闲状态：中断使能与外部触发关闭、序列为
    /// 单次 AIN0、完成标志已清。步骤 1/2 的通道引脚模拟端口配置由应用
    /// 完成。
    ///
    /// # Errors
    ///
    /// 时钟分频与采样周期的组合在当前时钟树下不可用（[`ConfigError`]，
    /// 见 [`Config::clock_div`] 与 [`SampleTime`]）；此时不改动硬件。
    ///
    /// # Panics
    ///
    /// 构造时 ADC 正在转换：`CLKDIV` 只能在空闲状态下修改（RM 18.5.2）。
    pub fn new(peri: Peri<'d, AdcPeri>, config: Config) -> Result<Self, ConfigError> {
        // 先校验再动硬件，错误路径不留下副作用。
        adc_clock(config.clock_div, config.sample_time)?;
        let regs = regs();
        clock::enable_peripheral(PeripheralGate::Adc, true);
        assert!(
            !is_busy(regs),
            "adc: ADC 正在转换，不能重新初始化（CLKDIV 仅空闲状态可修改，RM 18.5.2）"
        );
        regs.cr0().modify(|w| w.set_en(true));
        delay_adcstart();
        apply_config(regs, &config);
        let mut this = Self {
            peri,
            config,
            sequence_len: 1,
        };
        this.set_trigger(Trigger::None);
        this.configure_sequence(&Sequence::one(Channel::Ain0));
        this.clear_complete();
        Ok(this)
    }

    /// 当前配置。
    pub fn config(&self) -> Config {
        self.config
    }

    /// ADC 时钟频率（PCLK / 分频，RM 18.5.2 CLKDIV）。
    ///
    /// DS Rev1.20 表 5-25 按供电给出 ADC 时钟上限：AVCC ≥ 2.7V 为
    /// 24 MHz，2.4~2.7V 为 8 MHz，1.8~2.4V 为 4 MHz；下限 0.3 MHz 与
    /// 上述上限中的 24 MHz 由构造校验。
    pub fn clock(&self) -> Hertz {
        clocks().pclk / self.config.clock_div.divider()
    }

    /// 采样速率：ADC 时钟 ÷ [`SampleTime::conversion_clks`]（RM 18.3.2）。
    ///
    /// 下限 0.02 Msps 已由构造与 [`set_sample_time`](Self::set_sample_time)
    /// 校验；DS Rev1.20 表 5-25 按供电给出的上限为 AVCC ≥ 2.7V 时
    /// 1 Msps、2.4~2.7V 时 0.5 Msps、1.8~2.4V 时 0.25 Msps，HAL 不知道
    /// AVCC，由应用保证。1.8~2.4V 档在 ADC 时钟 4 MHz 下要求采样周期
    /// 至少 4（16 个 ADCCLK 恰为 250 ksps），[`Config::default`] 满足。
    pub fn sample_rate(&self) -> Hertz {
        self.clock() / self.config.sample_time.conversion_clks()
    }

    /// 使能 ADC 模块（`CR0.EN = 1`）并等待启动完成。
    ///
    /// [`new`](Self::new) 已使能；只在调用过 [`disable`](Self::disable)
    /// 之后需要。
    pub fn enable(&mut self) {
        let regs = regs();
        regs.cr0().modify(|w| w.set_en(true));
        delay_adcstart();
    }

    /// 关闭 ADC 模块（`CR0.EN = 0`）。
    ///
    /// # Panics
    ///
    /// 序列转换进行中。RM 18.5.2 `EN` 说明建议在空闲状态下关闭，以免
    /// 非预期行为。
    pub fn disable(&mut self) {
        let regs = regs();
        assert!(
            !is_busy(regs),
            "adc: ADC 正在转换，不能关闭（建议在空闲状态下关闭，RM 18.5.2）"
        );
        regs.cr0().modify(|w| w.set_en(false));
    }

    /// ADC 模块是否已使能（`CR0.EN`）。
    pub fn is_enabled(&self) -> bool {
        regs().cr0().read().en()
    }

    /// 序列是否正在转换。
    ///
    /// 读 `SQRSTART.START`：1 = SQR 转换中，0 = 空闲（RM 18.5.9）；扫描
    /// 完成后由硬件自动清 0。
    pub fn is_busy(&self) -> bool {
        is_busy(regs())
    }

    /// 切换参考电压（`CR0.REF`）。
    ///
    /// 外部参考要求 PA02 已配置为模拟端口（RM 18.4.1 步骤 2）。
    pub fn set_reference(&mut self, reference: Reference) {
        regs().cr0().modify(|w| w.set_ref_(reference.encode()));
        self.config.reference = reference;
    }

    /// 设置采样周期（`CR0.SAM`）。
    ///
    /// # Errors
    ///
    /// 新采样周期使采样率低于 DS Rev1.20 表 5-25 的下限 0.02 Msps
    /// （[`ConfigError::SampleRateTooLow`]，见 [`SampleTime`]）；寄存器
    /// 与配置都不变。
    pub fn set_sample_time(&mut self, sample_time: SampleTime) -> Result<(), ConfigError> {
        adc_clock(self.config.clock_div, sample_time)?;
        regs().cr0().modify(|w| w.set_sam(sample_time.encode()));
        self.config.sample_time = sample_time;
        Ok(())
    }

    /// 修改 ADC 时钟分频（`CR0.CLKDIV`）。
    ///
    /// 用于时钟树在运行中改变之后重新满足 RM 18.5.2 的分频约束与 DS 的
    /// ADC 时钟范围；校验规则与 [`new`](Self::new) 相同（按当前采样
    /// 周期检查采样率下限）。
    ///
    /// # Errors
    ///
    /// 分频在当前时钟树下不可用（[`ConfigError`]）；寄存器与配置都
    /// 不变。
    ///
    /// # Panics
    ///
    /// 序列转换进行中：`CLKDIV` 只能在空闲状态下修改（RM 18.5.2）。
    pub fn set_clock_div(&mut self, clock_div: ClockDiv) -> Result<(), ConfigError> {
        adc_clock(clock_div, self.config.sample_time)?;
        let regs = regs();
        assert!(
            !is_busy(regs),
            "adc: ADC 正在转换，不能修改时钟分频（仅空闲状态可修改，RM 18.5.2）"
        );
        regs.cr0().modify(|w| w.set_clkdiv(clock_div.encode()));
        self.config.clock_div = clock_div;
        Ok(())
    }

    /// 设置 IBAS 偏置电流（`CR0.IBSEL`）。
    pub fn set_bias_current(&mut self, bias_current: BiasCurrent) {
        regs().cr0().modify(|w| w.set_ibsel(bias_current.encode()));
        self.config.bias_current = bias_current;
    }

    // -----------------------------------------------------------------------
    // 序列配置与扫描转换（RM 18.3.3、18.4.1）
    // -----------------------------------------------------------------------

    /// 配置 SQR 扫描序列（`SQR0.CHxMUX` 与 `SQR1.CNT`，RM 18.4.1 步骤
    /// 7/8）。
    ///
    /// 序列在之后的每次启动（软件 [`start`](Self::start) 或外部触发）
    /// 生效，直到重新配置。未用到的槽写入 AIN0，它们不参与转换。
    ///
    /// # Panics
    ///
    /// 序列转换进行中：扫描中途改写 `SQR0`/`SQR1` 的后果手册未说明，
    /// 须在空闲状态（[`is_busy`](Self::is_busy) 为假）下重新配置。
    pub fn configure_sequence<const N: usize>(&mut self, seq: &Sequence<N>) {
        let regs = regs();
        assert!(
            !is_busy(regs),
            "adc: ADC 正在转换，不能重新配置序列（扫描中途改写 SQR0/SQR1 的后果手册未说明）"
        );
        let ch = seq.channels();
        // 未用到的槽写 AIN0（编码 0）：CNT 之外的槽不参与转换。
        let mux = |slot: usize| ch.get(slot).map_or(0, |c| c.encode());
        regs.sqr0().write(|w| {
            w.set_ch0mux(mux(0));
            w.set_ch1mux(mux(1));
            w.set_ch2mux(mux(2));
            w.set_ch3mux(mux(3));
        });
        regs.sqr1().write(|w| w.set_cnt((N - 1) as u8));
        self.sequence_len = N;
    }

    /// 当前序列的转换次数（1~4）。
    pub fn sequence_len(&self) -> usize {
        self.sequence_len
    }

    /// 启动一次 SQR 扫描转换。
    ///
    /// 按 RM 18.4.1 步骤 9/10：先清除完成标志，再写 `SQRSTART.START = 1`。
    /// 不阻塞，完成时 [`is_complete`](Self::is_complete) 为真。`START`
    /// 只写 1、从不写 0（RM 18.5.9 禁止写 0）；转换进行中再启动无效
    /// （同节说明）。
    pub fn start(&mut self) {
        let regs = regs();
        clear_complete(regs);
        regs.sqrstart().write(|w| w.set_start(true));
    }

    /// 扫描是否完成（`IFR.SQRIF`，RM 18.5.6）。
    pub fn is_complete(&self) -> bool {
        is_complete(regs())
    }

    /// 清除扫描完成标志（`ICR.SQRIC` 写 0 清除，RM 18.5.7）。
    pub fn clear_complete(&mut self) {
        clear_complete(regs());
    }

    /// 阻塞等待扫描完成。
    ///
    /// # Errors
    ///
    /// 超过 [`Config::timeout`] 仍未完成时返回 [`Error::Timeout`]。
    pub fn wait_complete(&mut self) -> Result<(), Error> {
        let regs = regs();
        let mut timeout = PollTimeout::new(self.config.timeout, clocks().pclk.0);
        loop {
            if is_complete(regs) {
                return Ok(());
            }
            if !timeout.tick() {
                return Err(Error::Timeout);
            }
        }
    }

    /// 指定转换槽的结果（`ADC_SQRRESULTx`，12 位，RM 18.5.5）。
    ///
    /// 结果在扫描完成后有效。
    ///
    /// # Panics
    ///
    /// `slot` 不小于当前序列长度。
    pub fn result(&self, slot: usize) -> u16 {
        assert!(slot < self.sequence_len, "adc: 转换槽超出当前序列长度");
        read_result(regs(), slot)
    }

    /// 读取当前序列全部槽的结果，下标即槽号。
    ///
    /// 结果在扫描完成后有效。
    ///
    /// # Panics
    ///
    /// `N` 与当前序列长度不一致。
    pub fn read_results<const N: usize>(&self) -> [u16; N] {
        assert!(N == self.sequence_len, "adc: 读取长度与当前序列长度不一致");
        let regs = regs();
        let mut results = [0u16; N];
        for (slot, r) in results.iter_mut().enumerate() {
            *r = read_result(regs, slot);
        }
        results
    }

    /// 配置序列、启动并阻塞等待完成，返回各槽结果（下标即槽号）。
    ///
    /// # Errors
    ///
    /// 等待完成超时（[`Error::Timeout`]）。
    ///
    /// # Panics
    ///
    /// 序列转换进行中（见
    /// [`configure_sequence`](Self::configure_sequence)）。
    pub fn blocking_read<const N: usize>(&mut self, seq: &Sequence<N>) -> Result<[u16; N], Error> {
        self.configure_sequence(seq);
        self.start();
        self.wait_complete()?;
        Ok(self.read_results())
    }

    /// 阻塞完成一路通道的一次转换。
    ///
    /// 等价于 `blocking_read(&Sequence::one(channel))`。
    ///
    /// # Errors
    ///
    /// 等待完成超时（[`Error::Timeout`]）。
    pub fn blocking_read_channel(&mut self, channel: Channel) -> Result<u16, Error> {
        self.blocking_read(&Sequence::one(channel))
            .map(|[value]| value)
    }

    // -----------------------------------------------------------------------
    // 外部触发与中断（RM 18.3.4、18.3.5）
    // -----------------------------------------------------------------------

    /// 选择外部触发源（`EXTTRIGGER.EXT_TRIG_EN`）：整字段写入单个编码。
    ///
    /// 选中 [`Trigger::None`] 之外的触发源时，按 RM 18.4.2 的步骤顺序
    /// 一并完成前置动作：置 `CR0.IE = 1`（步骤 5）→ 清除完成标志（步骤
    /// 11）→ 写触发源（步骤 12）。RM 的外部触发流程与厂商三个外部触发
    /// 例程（`adc_scan_sqr_hw_trig`/`ctrim_trig`/`lpuart_trig`）都在
    /// `IE = 1` 下进行；`IE = 0` 时触发是否有效，手册未说明，故按手册
    /// 流程置位。不需要中断服务时保持 NVIC 的 ADC 向量关闭即可（RM
    /// 18.5.8 说明）。
    ///
    /// [`Trigger::None`] 关闭外部触发，不改动 `IE` 与完成标志。
    pub fn set_trigger(&mut self, trigger: Trigger) {
        let regs = regs();
        if !matches!(trigger, Trigger::None) {
            regs.cr0().modify(|w| w.set_ie(true));
            clear_complete(regs);
        }
        regs.exttrigger()
            .write(|w| w.set_ext_trig_en(trigger.encode()));
    }

    /// 当前选中的外部触发源。
    pub fn trigger(&self) -> Trigger {
        Trigger::decode(regs().exttrigger().read().ext_trig_en())
    }

    /// 模块级中断使能（`CR0.IE`，RM 18.3.5 表 18-1）。
    ///
    /// 扫描完成标志 `IFR.SQRIF` 是唯一的 ADC 中断源，与 NVIC 向量
    /// `ADC`（中断号 24）对应；NVIC 侧的使能与绑定由应用完成。
    /// [`set_trigger`](Self::set_trigger) 选中触发源时会置位 `IE`，需要
    /// 关闭时在此传入 `false`。
    pub fn set_interrupt_enabled(&mut self, enable: bool) {
        regs().cr0().modify(|w| w.set_ie(enable));
    }
}

// ---------------------------------------------------------------------------
// AVCC 换算
// ---------------------------------------------------------------------------

/// VCAP 的标称电压（mV）。DS Rev1.20 表 5-4：1.52~1.68V，典型 1.6V。
pub const VCAP_MV: u32 = 1600;

/// 用 VCAP 通道的读数作基准，由 AVCC/3 通道的读数反推 AVCC（mV）。
///
/// 与厂商例程 `adc_scan_sqr_avcc` 的公式一致：
/// `AVCC = VCAP × (AVCC/3 读数 ÷ VCAP 读数) × 3`。
///
/// `vcap` 与 `avcc_div3` 须是在 [`Reference::Avcc`] 下取得的
/// [`Channel::Vcap`] 与 [`Channel::AvccDiv3`] 读数：两路都以 AVCC 为
/// 参考，读数与 AVCC 成反比，相除后约掉。结果取 VCAP 的标称值，
/// 精度受 VCAP（±5%）与 AVCC/3 分压（±3%）的容差限制，仅供电压
/// 量级参考。内部定点计算，无浮点。
///
/// `vcap` 为 0 时无法相除，返回 `None`。
pub fn avcc_millivolts(vcap: u16, avcc_div3: u16) -> Option<u32> {
    if vcap == 0 {
        return None;
    }
    Some(VCAP_MV * 3 * u32::from(avcc_div3) / u32::from(vcap))
}

// ---------------------------------------------------------------------------
// 引脚映射（手写，出处：RM 18.5.3 CH0MUX 位表与 DS Rev1.20 第 3 章引脚表）
// ---------------------------------------------------------------------------

macro_rules! impl_ain_pin {
    ($pin:ident => $ch:literal) => {
        impl AinPin for crate::peripherals::$pin {
            const CHANNEL: u8 = $ch;
        }
    };
}

// 三种封装都引出的 AIN 引脚。
impl_ain_pin!(PA00 => 0);
impl_ain_pin!(PA02 => 1);
impl_ain_pin!(PA03 => 2);
impl_ain_pin!(PA09 => 4);
impl_ain_pin!(PA10 => 5);
impl_ain_pin!(PA11 => 6);
impl_ain_pin!(PA12 => 7);
// AIN3 PA05，仅 20 引脚封装引出。
#[cfg(feature = "hc32l021-20pin")]
impl_ain_pin!(PA05 => 3);

// ---------------------------------------------------------------------------
// 寄存器操作与校验（私有）
// ---------------------------------------------------------------------------

/// PAC 寄存器块（`Copy`，按值传递）。
fn regs() -> Regs {
    pac::ADC
}

/// `SQRSTART.START`：1 = SQR 转换中（RM 18.5.9）。
fn is_busy(regs: Regs) -> bool {
    regs.sqrstart().read().start()
}

/// `IFR.SQRIF`（RM 18.5.6）。
fn is_complete(regs: Regs) -> bool {
    regs.ifr().read().sqrif()
}

/// 清除 `SQRIF`：`ICR.SQRIC` 写 0 清除（RM 18.5.7）。
///
/// `ICR` 只写且读出恒为 1，显式写全字：目标位写 0，其余位写 0（RM
/// 18.4.2 步骤 11 即「设置 ADC_ICR 为 0x0」）。
fn clear_complete(regs: Regs) {
    regs.icr().write(|w| w.set_sqric(false));
}

/// 读 `ADC_SQRRESULTx`（槽 0~3）。
fn read_result(regs: Regs, slot: usize) -> u16 {
    match slot {
        0 => regs.sqrresult0().read().result(),
        1 => regs.sqrresult1().read().result(),
        2 => regs.sqrresult2().read().result(),
        _ => regs.sqrresult3().read().result(),
    }
}

/// 写 `CR0` 的配置字段（RM 18.4.1 步骤 5/6）并关闭模块级中断。
///
/// `CR0` 用读-改-写：保留位的读出值与写 0 的影响 RM 未说明，整字写会
/// 把读出的保留位一并清掉，保守起见不改写它们。
fn apply_config(regs: Regs, config: &Config) {
    regs.cr0().modify(|w| {
        w.set_ref_(config.reference.encode());
        w.set_sam(config.sample_time.encode());
        w.set_clkdiv(config.clock_div.encode());
        w.set_ibsel(config.bias_current.encode());
        w.set_ie(false);
    });
}

/// DS Rev1.20 表 5-25 `f_S` 的下限（Hz）：一次转换不超过 50 µs。
const SAMPLE_RATE_MIN_HZ: u32 = 20_000;

/// 校验 `clock_div` 与 `sample_time` 的组合在当前时钟树下可用，返回
/// ADC 时钟频率。
fn adc_clock(clock_div: ClockDiv, sample_time: SampleTime) -> Result<Hertz, ConfigError> {
    let clocks = clocks();
    // RM 18.5.2 CLKDIV 注：HCLK 所选择的系统时钟分频大于 1 分频时，必须
    // 将 CLKDIV 的分频设置为大于 1 分频。
    if clocks.hclk.0 != clocks.sys.0 && clock_div == ClockDiv::Div1 {
        return Err(ConfigError::ClockDivRequired);
    }
    let adcclk = clocks.pclk / clock_div.divider();
    // DS Rev1.20 表 5-25 `f_ADCCLK`：0.3~24 MHz。
    if !(300_000..=24_000_000).contains(&adcclk.0) {
        return Err(ConfigError::ClockOutOfRange);
    }
    // 同表 `f_S` 下限 0.02 Msps：f_S = f_ADCCLK / (采样周期 + 12)。
    if adcclk.0 / sample_time.conversion_clks() < SAMPLE_RATE_MIN_HZ {
        return Err(ConfigError::SampleRateTooLow);
    }
    Ok(adcclk)
}

/// `CR0.EN` 置 1 后的启动等待（RM 18.4.1 步骤 4：延迟 `T_ADCSTART`
/// 最大时间；DS Rev1.20 表 5-25：最大 10 µs）。
///
/// 厂商 `DDL_Delay10us` 依赖 `SystemInit` 配好的 SysTick；HAL 的初始化
/// 路径不配置 SysTick（应用常把它用作自己的延时基准），因此按当前
/// HCLK 空转。循环体为 `nop` + 自减 + 跳转：release（`opt-level = "s"`
/// + LTO）与 dev（`opt-level = "s"`）两种板包档位的反汇编均为
/// `nop`/`subs`/`bne.n`、无展开，M0+ 上每轮 4 个 HCLK 周期；未优化构建
/// 每轮含函数调用，只会更长。迭代次数按每轮 `LOOP_CYCLES` 个周期折算，
/// 并取 `MARGIN` 倍余量，保证实际等待不少于 `T_ADCSTART`。
fn delay_adcstart() {
    /// `T_ADCSTART` 最大值（µs）。
    const T_ADCSTART_US: u32 = 10;
    /// 每次迭代的 HCLK 周期数下界。
    const LOOP_CYCLES: u32 = 4;
    /// 余量倍数。
    const MARGIN: u32 = 2;
    /// 目标周期数 = HCLK × `T_ADCSTART` × `MARGIN`，折算成单次除法：
    /// 1_000_000 µs/s ÷（`T_ADCSTART` × `MARGIN`）= 50_000。
    ///
    /// 不能改成「先 `hclk / 1_000_000` 再乘」：HCLK 低于 1 MHz 时商为
    /// 0，等待会塌缩到一轮（约 4~8 µs），低于 `T_ADCSTART`。
    const CYCLES_DIVISOR: u32 = 1_000_000 / (T_ADCSTART_US * MARGIN);

    let hclk = clocks().hclk.0;
    let cycles = hclk / CYCLES_DIVISOR + LOOP_CYCLES;
    for _ in 0..(cycles / LOOP_CYCLES).max(1) {
        cortex_m::asm::nop();
    }
}
