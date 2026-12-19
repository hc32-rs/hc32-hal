//! HC32L021 时钟树配置（RM 6.1/6.2）。
//!
//! 本系列的时钟模型与 L110/L13x/F420 都不同，公开类型独立放在这里：
//!
//! - 系统时钟源（`SYSCTRL0.CLKSW`，3 位，RM 6.6.2）：`RC48M`（内部高速
//!   RC，4/6/32/48 MHz 四档出厂校准）、`EXTH`（PA11 外部有源时钟输入，
//!   不支持晶体）、`RCL`（内部低速 RC，高性能/低功耗 × 32.768/38.4 kHz）、
//!   `XTL`（32.768 kHz 外部低速晶振，或 PA07 的 EXTL 外部输入）；
//! - 只有一级分频 `SYSCTRL0.HCLK_PRS`（/1~/128），没有独立的 PCLK 分频，
//!   因此 `Clocks::pclk` 恒等于 `hclk`；
//! - 没有 PLL；最高 HCLK 48 MHz。
//!
//! FLASH 等待周期只有 0（0~24 MHz）与 1（24~48 MHz）两档（RM 4.2.2），
//! [`init`] 在切换前按新旧 HCLK 中较高者设置、切换后按新 HCLK 复位
//! （RM 6.2.1/6.2.2.1 步骤 4/7）。

use super::{Clocks, backend};
use crate::Hertz;
use crate::time::Prescaler;
use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};

// 由时钟配置记录 RCL 档位；硬件 TRIM 不能可靠反推出频率。
static RCL_FREQUENCY: AtomicU8 = AtomicU8::new(0);
static CLOCK_CONFIGURING: AtomicBool = AtomicBool::new(false);

struct ClockConfigGuard;
impl ClockConfigGuard {
    fn acquire() -> Self {
        cortex_m::interrupt::free(|_| {
            assert!(
                !CLOCK_CONFIGURING.load(Ordering::Relaxed),
                "clock: 时钟配置不可重入"
            );
            CLOCK_CONFIGURING.store(true, Ordering::Relaxed);
        });
        Self
    }
}
impl Drop for ClockConfigGuard {
    fn drop(&mut self) {
        CLOCK_CONFIGURING.store(false, Ordering::Relaxed);
    }
}
fn rcl_code(freq: RclFreq) -> u8 {
    match freq {
        RclFreq::Hpm32_768 => 1,
        RclFreq::Hpm38_4 => 2,
        RclFreq::Lpm32_768 => 3,
        RclFreq::Lpm38_4 => 4,
    }
}

pub(crate) fn rtc_rcl_ready() -> bool {
    !CLOCK_CONFIGURING.load(Ordering::Relaxed)
        && matches!(RCL_FREQUENCY.load(Ordering::Relaxed), 1 | 3)
        && backend::read_sysctrl0().rcl_en()
        && backend::read_rcl_cr().stable()
}

// ---------------------------------------------------------------------------
// 时钟源
// ---------------------------------------------------------------------------

/// 系统时钟源（SYSCTRL0.CLKSW，RM 6.6.2 位 7:5）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Sysclk {
    /// 内部高速 RC（编码 0，复位默认）。
    Rc48m,
    /// PA11 外部有源时钟输入（编码 1）。
    Exth,
    /// 内部低速 RC（编码 2）。
    Rcl,
    /// 外部低速晶振或 PA07 外部输入（编码 3）。
    Xtl,
}

impl Sysclk {
    /// 寄存器编码。
    pub const fn encode(self) -> u8 {
        match self {
            Sysclk::Rc48m => 0,
            Sysclk::Exth => 1,
            Sysclk::Rcl => 2,
            Sysclk::Xtl => 3,
        }
    }

    /// 从寄存器编码还原；RM 6.6.2 标明 4~7 为禁止设置，返回 `None`。
    pub const fn decode(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Sysclk::Rc48m),
            1 => Some(Sysclk::Exth),
            2 => Some(Sysclk::Rcl),
            3 => Some(Sysclk::Xtl),
            _ => None,
        }
    }
}

/// RC48M 输出频率档位（RC48M_CR.FSEL，RM 6.6.5 位 17:16）。
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum Rc48mFreq {
    /// 4 MHz（FSEL = 00），上电复位默认。
    #[default]
    Mhz4,
    /// 6 MHz（FSEL = 01）。
    Mhz6,
    /// 32 MHz（FSEL = 10）。
    Mhz32,
    /// 48 MHz（FSEL = 11）。
    Mhz48,
}

impl Rc48mFreq {
    /// 该档位的标称输出频率。
    pub const fn frequency(self) -> Hertz {
        match self {
            Rc48mFreq::Mhz4 => Hertz::mhz(4),
            Rc48mFreq::Mhz6 => Hertz::mhz(6),
            Rc48mFreq::Mhz32 => Hertz::mhz(32),
            Rc48mFreq::Mhz48 => Hertz::mhz(48),
        }
    }

    /// 出厂校准字所在地址（SDK `RC48M_CR_TRIM_*_VAL`）。
    ///
    /// 字内含 FSEL 与 TRIMF/TRIMC，RM 6.2.2.2 要求整字加载到 RC48M_CR。
    const fn trim_addr(self) -> *const u32 {
        match self {
            Rc48mFreq::Mhz48 => 0x0010_07B0 as *const u32,
            Rc48mFreq::Mhz32 => 0x0010_07B4 as *const u32,
            Rc48mFreq::Mhz6 => 0x0010_07B8 as *const u32,
            Rc48mFreq::Mhz4 => 0x0010_07BC as *const u32,
        }
    }

    /// 读取出厂校准字。
    fn trim_word(self) -> u32 {
        // safety: 芯片固定的已映射只读校准区，厂商保证有数据（RM 6.1.2.1
        // 「出厂时已预置校准好的 4 个频率配置值」）。
        unsafe { self.trim_addr().read_volatile() }
    }
}

/// RCL 输出频率档位（RCL_CR.MSEL 选择高性能/低功耗，TRIM 选 32.768/
/// 38.4 kHz，RM 6.6.6）。
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum RclFreq {
    /// 高性能 32.768 kHz（MSEL = 0），上电复位默认。
    #[default]
    Hpm32_768,
    /// 高性能 38.4 kHz（MSEL = 0）。
    Hpm38_4,
    /// 低功耗 32.768 kHz（MSEL = 1）。
    Lpm32_768,
    /// 低功耗 38.4 kHz（MSEL = 1）。
    Lpm38_4,
}

impl RclFreq {
    /// 标称输出频率。
    pub const fn frequency(self) -> Hertz {
        match self {
            RclFreq::Hpm32_768 | RclFreq::Lpm32_768 => Hertz(32_768),
            RclFreq::Hpm38_4 | RclFreq::Lpm38_4 => Hertz(38_400),
        }
    }

    /// 出厂校准字所在地址（SDK `RCL_CR_TRIM_*_VAL`）。
    const fn trim_addr(self) -> *const u32 {
        match self {
            RclFreq::Hpm32_768 | RclFreq::Lpm32_768 => 0x0010_07A8 as *const u32,
            RclFreq::Hpm38_4 | RclFreq::Lpm38_4 => 0x0010_07AC as *const u32,
        }
    }

    /// 是否低功耗档（RCL_CR.MSEL，位 16）。
    const fn low_power(self) -> bool {
        matches!(self, RclFreq::Lpm32_768 | RclFreq::Lpm38_4)
    }

    /// 整字写入 RCL_CR 的值：出厂校准字，低功耗档或入 MSEL。
    fn trim_word(self) -> u32 {
        // safety: 芯片固定的已映射只读校准区，厂商保证有数据（RM 6.1.2.2）。
        let word = unsafe { self.trim_addr().read_volatile() };
        if self.low_power() {
            word | 0x0001_0000
        } else {
            word
        }
    }
}

/// XTL 振荡幅度档位（XTL_CR.AMP_SEL，RM 6.6.7 位 3:2）。
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum XtlAmplitude {
    /// 最小振幅（编码 00）。
    Min,
    /// 正常振幅（编码 01）。
    Normal,
    /// 较大振幅（编码 10），SDK 推荐值，也是复位默认。
    #[default]
    Large,
    /// 最大振幅（编码 11）。
    Max,
}

impl XtlAmplitude {
    const fn encode(self) -> u8 {
        match self {
            XtlAmplitude::Min => 0,
            XtlAmplitude::Normal => 1,
            XtlAmplitude::Large => 2,
            XtlAmplitude::Max => 3,
        }
    }
}

/// XTL 晶振驱动能力（XTL_CR.DRIVER，RM 6.6.7 位 1:0）。
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum XtlDriver {
    /// 最弱驱动（编码 00）。
    Weakest,
    /// 较弱驱动（编码 01），SDK 推荐值，也是复位默认。
    #[default]
    Weak,
    /// 较强驱动（编码 10）。
    Stronger,
    /// 最强驱动（编码 11）。
    Strongest,
}

impl XtlDriver {
    const fn encode(self) -> u8 {
        match self {
            XtlDriver::Weakest => 0,
            XtlDriver::Weak => 1,
            XtlDriver::Stronger => 2,
            XtlDriver::Strongest => 3,
        }
    }
}

/// XTL 稳定时间档位（XTL_CR.STARTUP，RM 6.6.7 位 5:4）。
///
/// 本系列的档位与 L110/L13x 不同：4096/8192/16384/32768 个周期。
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum XtlStartup {
    /// 4096 周期（编码 00）。
    Cycles4096,
    /// 8192 周期（编码 01）。
    Cycles8192,
    /// 16384 周期（编码 10），SDK 推荐值，也是复位默认。
    #[default]
    Cycles16384,
    /// 32768 周期（编码 11）。
    Cycles32768,
}

impl XtlStartup {
    const fn encode(self) -> u8 {
        match self {
            XtlStartup::Cycles4096 => 0,
            XtlStartup::Cycles8192 => 1,
            XtlStartup::Cycles16384 => 2,
            XtlStartup::Cycles32768 => 3,
        }
    }
}

/// XTL 配置：32.768 kHz 外部低速晶振，或 PA07 的 EXTL 外部有源时钟。
///
/// RM 6.1.2.4：XTL 需外接 32.768 kHz 低功耗晶振（PA06 = XTLO、
/// PA07 = XTLI，两脚都配为模拟端口）；也支持不接晶体、直接从 EXTL_IN
/// （PA07）输入有源时钟，此时 PA07 配为数字 GPIO 输入并置
/// `SYSCTRL1.EXTL_EN`。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XtlConfig {
    /// 振荡幅度档位（AMP_SEL）。
    pub amplitude: XtlAmplitude,
    /// 驱动能力档位（DRIVER）。
    pub driver: XtlDriver,
    /// 稳定时间档位（STARTUP）。
    pub startup: XtlStartup,
    /// `false` = 晶振，`true` = PA07 外部有源时钟输入（EXTL）。
    pub bypass: bool,
    /// 晶振或外部输入的频率。
    ///
    /// 晶振模式（`bypass = false`）固定 32.768 kHz（RM 6.1.2.4、DS Rev1.20
    /// 表 5-12）；EXTL 外部输入（`bypass = true`）范围 1 Hz~1 MHz（DS
    /// Rev1.20 表 5-11）。`clock::init` 按模式校验。
    pub freq: Hertz,
}

impl XtlConfig {
    /// 32.768 kHz 晶振（PA06/PA07 模拟端口）。
    pub const fn crystal() -> Self {
        Self {
            amplitude: XtlAmplitude::Large,
            driver: XtlDriver::Weak,
            startup: XtlStartup::Cycles16384,
            bypass: false,
            freq: Hertz(32_768),
        }
    }

    /// PA07 外部有源时钟输入（EXTL）。
    pub const fn bypass(freq: Hertz) -> Self {
        Self {
            amplitude: XtlAmplitude::Large,
            driver: XtlDriver::Weak,
            startup: XtlStartup::Cycles16384,
            bypass: true,
            freq,
        }
    }
}

impl Default for XtlConfig {
    fn default() -> Self {
        Self::crystal()
    }
}

// ---------------------------------------------------------------------------
// 分频
// ---------------------------------------------------------------------------

/// HCLK 分频（SYSCTRL0.HCLK_PRS，RM 6.6.2 位 10:8）。
///
/// 判别值即寄存器编码（log2 分频比）。本系列没有独立的 PCLK 分频，
/// 外设时钟等于 HCLK。
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum HclkPrescaler {
    /// SystemClk/1（编码 0，复位默认）。
    #[default]
    Div1 = 0,
    /// SystemClk/2。
    Div2 = 1,
    /// SystemClk/4。
    Div4 = 2,
    /// SystemClk/8。
    Div8 = 3,
    /// SystemClk/16。
    Div16 = 4,
    /// SystemClk/32。
    Div32 = 5,
    /// SystemClk/64。
    Div64 = 6,
    /// SystemClk/128。
    Div128 = 7,
}

impl Prescaler for HclkPrescaler {
    fn num(&self) -> u32 {
        1
    }

    fn denom(&self) -> u32 {
        1u32 << (*self as u32)
    }
}

// ---------------------------------------------------------------------------
// 配置与初始化
// ---------------------------------------------------------------------------

/// HC32L021 时钟配置。
#[derive(Debug, Copy, Clone)]
pub struct Config {
    /// 系统时钟源。
    pub sys: Sysclk,
    /// RC48M 档位。
    ///
    /// 无论 `sys` 选哪个源都会装载该档位的出厂校准字并使能 RC48M：
    /// 它是复位默认源，也是运行中重新配置时钟时的安全中转源
    /// （RM 6.1.2.1 建议深度休眠前切回 RC48M）。
    pub rc48m: Rc48mFreq,
    /// EXTH 外部有源时钟频率（PA11 输入）；`sys = Exth` 时必须提供。
    pub exth: Option<Hertz>,
    /// RCL 档位。提供时即使系统时钟另选其他源，也会启动 RCL；
    /// `sys = Rcl` 时必须提供。RTC 使用 RCL 时选 32.768 kHz。
    pub rcl: Option<RclFreq>,
    /// XTL/EXTL 配置；`sys = Xtl` 时必须提供。
    pub xtl: Option<XtlConfig>,
    /// HCLK 分频。
    pub hclk_pre: HclkPrescaler,
}

impl Default for Config {
    /// 复位默认：RC48M 4 MHz、不分频。
    fn default() -> Self {
        Self {
            sys: Sysclk::Rc48m,
            rc48m: Rc48mFreq::Mhz4,
            exth: None,
            rcl: None,
            xtl: None,
            hclk_pre: HclkPrescaler::Div1,
        }
    }
}

/// FLASH 读等待周期：HCLK ≤ 24 MHz 为 0，24~48 MHz 为 1（RM 4.2.2）。
const fn flash_wait(hclk: u32) -> u8 {
    if hclk <= 24_000_000 { 0 } else { 1 }
}

/// XTL/EXTL 需要 PA06（XTLO）与 PA07（XTLI/EXTL_IN）两个引脚
/// （RM 6.1 时钟管脚表、DS Rev1.20 3.2 引脚功能说明的 ANALOG 列）。
///
/// QFN14 封装的 HC32L021B8UB 不引出这两脚，DS Rev1.20 表 1.1「型号功能
/// 对比表」也把它的外部低速晶振列为「-」。时钟后端按固定引脚号配置
/// XTL，无法从引脚单例集合发现缺脚，因此在这里按当前封装显式拒绝，
/// 避免去配置未引出的引脚并空转到超时。
fn assert_xtl_pins_available() {
    assert!(
        crate::peripherals::has_pa_pin(6) && crate::peripherals::has_pa_pin(7),
        "clock: 当前封装未引出 PA06/PA07，XTL/EXTL 不可用（DS Rev1.20 表 1.1：HC32L021B8UB 不支持外部低速晶振）"
    );
}

/// 校验配置并返回（系统时钟频率，HCLK 频率）。
fn configured_frequencies(config: &Config) -> (Hertz, Hertz) {
    if let Some(exth) = config.exth {
        // DS Rev1.20 表 5-10 外部输入高速时钟特性：f_EXTH 最小 4 MHz、
        // 典型 8 MHz、最大 24 MHz；表 1.1 与 2.4 同样写作「EXTH 4~24MHz」。
        assert!(
            (4_000_000..=24_000_000).contains(&exth.0),
            "clock: EXTH 频率必须在 4~24MHz（DS Rev1.20 表 5-10）"
        );
    }
    if let Some(xtl) = config.xtl {
        assert_xtl_pins_available();
        if xtl.bypass {
            // EXTL 外部低速时钟输入：DS Rev1.20 表 5-11 f_EXTL 最小 0、
            // 典型 32.768 kHz、最大 1000 kHz。0 Hz 不能作系统时钟。
            assert!(
                xtl.freq.0 > 0 && xtl.freq.0 <= 1_000_000,
                "clock: EXTL 频率必须在 1Hz~1MHz（DS Rev1.20 表 5-11）"
            );
        } else {
            // 晶振模式固定 32.768 kHz（RM 6.1.2.4、DS 表 5-12 振荡频率）。
            assert!(
                xtl.freq.0 == 32_768,
                "clock: XTL 晶振频率固定为 32.768kHz（RM 6.1.2.4、DS Rev1.20 表 5-12）"
            );
        }
    }
    let sys = match config.sys {
        Sysclk::Rc48m => config.rc48m.frequency(),
        Sysclk::Exth => config.exth.expect("clock: sys = Exth 需要 config.exth"),
        Sysclk::Rcl => config
            .rcl
            .expect("clock: sys = Rcl 需要 config.rcl")
            .frequency(),
        Sysclk::Xtl => config.xtl.expect("clock: sys = Xtl 需要 config.xtl").freq,
    };
    let hclk = sys / config.hclk_pre;
    assert!(
        hclk.0 <= 48_000_000,
        "clock: HCLK 不能超过 48MHz（RM 4.2.2 FLASH 最快取指与器件上限）"
    );
    (sys, hclk)
}

/// 各时钟源等待稳定标志的墙钟目标。
///
/// RC48M/RCL 的起振时间在微秒量级（DS Rev1.20 表 5-13 `t_su` 最大
/// 20.1 µs、表 5-14 启动时间典型 150 µs），2 s 已是极大余量；RM 未说明
/// 写 `RC48M_CR` 换频后 `STABLE` 的行为（台账已登记），故不再收紧。
///
/// XTL 必须单独放宽：DS Rev1.20 表 5-12 `T_start`（从软件使能 XTL 到
/// 得到稳定 32768 Hz 振荡的总时间）典型值 **2000 ms**，且注 4 说明该值
/// 是在 `XTL_CR[3:0]=0b1001` + `XTL_CR[5:4]=0b10`（STARTUP=16384）下用
/// 标准晶体测得、「可能因晶体制造商和型号的不同而变化较大」。也就是说
/// `STARTUP` 计数（16384 周期 ≈ 500 ms）只是总起振时间的一部分；取
/// STARTUP 最大档 32768 周期时该计数本身约 1 s（比 `T_start` 测量所用的
/// 16384 档再多约 0.5 s）。取 5 s 覆盖典型值的两倍半。
fn stable_timeout_ms(source: Sysclk) -> u32 {
    match source {
        Sysclk::Rc48m | Sysclk::Rcl => 2_000,
        Sysclk::Xtl => 5_000,
        // EXTH 没有稳定标志，循环首轮即返回，取值不参与实际等待。
        Sysclk::Exth => 1,
    }
}

/// 每次轮询的 HCLK 周期数，按 release 反汇编实测。指令形状随源与编译器
/// 寄存器分配而不同（M0+ 时序：`ldr` 2、单周期指令 1、命中跳转 2~3、
/// 未命中跳转 1）。寄存器归属按 `hc32-ddl-data` SVD 核对：RC48M_CR 偏移
/// `0x0C`（STABLE 位 31）、RCL_CR 偏移 `0x14`（STABLE 位 12）、XTL_CR
/// 偏移 `0x18`（STABLE 位 6）：
///
/// - RC48M（`ldr [RC48M_CR]` + `cmp #0` + `bmi` 未命中 + `subs` + `bne`
///   命中）= 7~8；
/// - RCL（`ldr [RCL_CR]` + `lsls #19` + `bpl` **等待期间命中** + `subs` +
///   `bne` 命中）= 8~10；
/// - XTL 晶振（`ldr [XTL_CR]` + `lsls #25` + `bmi` 未命中 + `subs` +
///   `bne` 命中）= 7~8；
/// - EXTL 旁路（同上，另有一条超时 `beq` 未命中与回跳 `b` 命中）= 8~9。
///
/// 取 7 作为四处的**下界**：轮询次数按「目标时长 ÷ 7」折算，而实际每轮
/// 周期数 ≥ 7，所以实际超时不短于目标（RC48M/RCL 目标 2 s → 约
/// 2.0~2.9 s，XTL/EXTL 目标 5 s → 约 5.0~6.4 s）。HCLK > 24 MHz 时
/// `FLASH_CR.WAIT = 1` 让每次取指多一个周期，实际超时还会略长。这是
/// 安全网而非精确定时。
const STABLE_POLL_CYCLES: u32 = 7;

/// 等待时钟源稳定标志，超时 panic。
///
/// `hclk` 必须是等待期间**实际**的 HCLK：超时按墙钟时间折算成轮询次数，
/// 传大了会在低频系统时钟下空转远超预期（重入 `init` 且当前源是 RCL 时
/// 尤其明显），传小了会误判超时。调用方按 [`transit_hclk`] 与
/// [`current_hclk_for_rc48m_wait`] 取值。
fn wait_stable(source: Sysclk, hclk: u32) {
    // 轮询次数 = 目标时长 × HCLK / 每次轮询周期数；下限只防止 hclk 异常
    // 为 0 时不轮询，不抬高超时。计数用 u32：最大 48 MHz × 5 s / 7 ≈
    // 34_000_000 次，远小于 u32 上限，避免 thumbv6m 上 64 位自增/比较的
    // 额外指令。
    let iterations =
        (hclk as u64 * stable_timeout_ms(source) as u64 / 1_000 / STABLE_POLL_CYCLES as u64)
            .clamp(16, u32::MAX as u64) as u32;
    for _ in 0..iterations {
        let stable = match source {
            Sysclk::Rc48m => backend::read_rc48m_cr().stable(),
            Sysclk::Exth => true,
            Sysclk::Rcl => backend::read_rcl_cr().stable(),
            Sysclk::Xtl => backend::read_xtl_cr().stable(),
        };
        if stable {
            return;
        }
    }
    panic!("clock: 等待时钟源稳定超时");
}

/// 系统时钟源为 RC48M 时的 HCLK：RC48M 档位频率 / 当前 `HCLK_PRS`。
///
/// `init` 在切换完成前不改 `HCLK_PRS`，因此只要 `CLKSW` 已指向 RC48M
/// （写完 `RC48M_CR` 之后、切到目标源之前的那些等待），这就是实际 HCLK。
/// `CLKSW` 仍指向旧源时不能用它，见 [`current_hclk_for_rc48m_wait`]。
fn transit_hclk(config: &Config) -> u32 {
    let prs = 1u32 << backend::read_sysctrl0().hclk_prs();
    config.rc48m.frequency().0 / prs
}

/// `enable_source(Rc48m)` 等待 `RC48M_CR.STABLE` 期间的实际 HCLK。
///
/// `init` 是先装载 RC48M 再切 `CLKSW`，所以这次等待分两种情形：
///
/// - `CLKSW` 已指向 RC48M（复位默认，RM 6.6.2 复位值 0x0000_8001）：写
///   `RC48M_CR` 会立刻改变系统时钟（RM 6.2.2.2），HCLK = [`transit_hclk`]；
/// - `CLKSW` 仍指向旧源（重入 `init` 且当前源是 RCL/XTL/EXTH）：写
///   `RC48M_CR` 尚未影响系统时钟，HCLK 仍是旧源频率，取上次
///   `store_clocks` 的快照。
fn current_hclk_for_rc48m_wait(config: &Config) -> u32 {
    if backend::read_sysctrl0().clksw() == Sysclk::Rc48m.encode() {
        transit_hclk(config)
    } else {
        super::clocks().hclk.0
    }
}

/// `delay_cycles` 每次循环的 HCLK 周期数，release 反汇编实测为
/// `nop`（1）+ `subs`（1）+ `bne` 跳转命中（2）≈ 4。
const DELAY_LOOP_CYCLES: u32 = 4;

/// 按保守 HCLK 空转约 `cycles` 个 HCLK 周期。
fn delay_cycles(cycles: u32) {
    for _ in 0..(cycles / DELAY_LOOP_CYCLES).max(1) {
        cortex_m::asm::nop();
    }
}

/// RM 6.6.6 RCL_CR.TRIM 说明：「加载校准值的间隔必须大于 6 个 RCL
/// 时钟周期」。
///
/// 换算成 HCLK 周期数：按最慢档 32.768 kHz 取 6 个周期（≈183 µs），
/// 向上取整后再留少量余量。`hclk` 须不小于实际 HCLK，调用方传入
/// 切换过程中可能出现的最大 HCLK。
fn rcl_load_interval_cycles(hclk: u32) -> u32 {
    ((hclk as u64 * 6 + 32_767) / 32_768) as u32 + 8
}

/// 打开新时钟源并等待稳定（RM 6.2.2.1 步骤 1~3、5）。
///
/// `busy_hclk` 是切换过程中可能出现的最大 HCLK，用于把手册要求的
/// 等待时间换算成空转次数。
fn enable_source(config: &Config, source: Sysclk, busy_hclk: u32, wait_hclk: u32) {
    match source {
        Sysclk::Rc48m => {
            // RC48M_CR 整字加载出厂校准字（RM 6.2.2.2）。
            backend::write_rc48m_cr(config.rc48m.trim_word());
            if !backend::read_sysctrl0().rc48m_en() {
                backend::modify_sysctrl0(|w| w.set_rc48m_en(true));
            }
            wait_stable(Sysclk::Rc48m, current_hclk_for_rc48m_wait(config));
        }
        Sysclk::Exth => {
            // RM 6.1.2.3：EXTH_IN（PA11）配为 GPIO 输入，再置 EXTH_EN。
            crate::gpio::backend_setup_exth_pin();
            backend::modify_sysctrl1(|w| w.set_exth_en(true));
            // EXTH 没有稳定标志位，RM 未要求等待。
        }
        Sysclk::Rcl => {
            let rcl = config.rcl.expect("clock: sys = Rcl 需要 config.rcl");
            // 相同档位且已稳定时保留正在运行的 RCL，避免干扰其用户。
            if RCL_FREQUENCY.load(Ordering::Relaxed) == rcl_code(rcl)
                && backend::read_sysctrl0().rcl_en()
                && backend::read_rcl_cr().stable()
            {
                return;
            }
            backend::write_rcl_cr(rcl.trim_word());
            // 连续两次以 RCL 为源的 init 会让两次校准值加载挨得很近，
            // 写后补足 RM 6.6.6 要求的间隔。
            delay_cycles(rcl_load_interval_cycles(busy_hclk));
            if !backend::read_sysctrl0().rcl_en() {
                backend::modify_sysctrl0(|w| w.set_rcl_en(true));
            }
            wait_stable(Sysclk::Rcl, wait_hclk);
        }
        Sysclk::Xtl => {
            let xtl = config.xtl.expect("clock: sys = Xtl 需要 config.xtl");
            // RM 6.2.2.1 步骤 1/2：先配引脚，再配振荡参数。
            crate::gpio::backend_setup_xtl_pins(xtl.bypass);
            backend::modify_xtl_cr(|w| {
                w.set_driver(xtl.driver.encode());
                w.set_amp_sel(xtl.amplitude.encode());
                w.set_startup(xtl.startup.encode());
            });
            if xtl.bypass {
                // EXTL：外部有源时钟从 PA07 输入，不使能晶体振荡电路
                // （SDK `SYSCTRL_ClockSrcEnable` 在 EXTL 分支最后清 XTL_EN）。
                //
                // 复位默认 XTL_ALWAYS_ON = 1（RM 6.6.3 复位值 0x0000_0008），
                // 置位时 XTL_EN 只可置位；这里与晶振分支一样先解除，否则
                // 下面清 XTL_EN 无效、晶体振荡电路停不下来。应用显式配置
                // EXTL 属有意重配 XTL 路径，改变该位是预期行为。
                backend::modify_sysctrl1(|w| {
                    w.set_extl_en(true);
                    w.set_xtl_always_on(false);
                });
                wait_stable(Sysclk::Xtl, wait_hclk);
                backend::modify_sysctrl0(|w| w.set_xtl_en(false));
            } else {
                // 复位值 SYSCTRL1.XTL_ALWAYS_ON = 1（RM 6.6.3 复位值
                // 0x0000_0008），置位后 SYSCTRL0.XTL_EN 只能置位；这里
                // 先解除，避免后续关闭 XTL 时清零无效。
                backend::modify_sysctrl1(|w| {
                    w.set_xtl_always_on(false);
                    w.set_extl_en(false);
                });
                backend::modify_sysctrl0(|w| w.set_xtl_en(true));
                wait_stable(Sysclk::Xtl, wait_hclk);
            }
        }
    }
}

/// 关闭不再使用的时钟源（RM 6.2.2.1 步骤 8）。
fn disable_source(source: Sysclk) {
    match source {
        Sysclk::Rc48m => backend::modify_sysctrl0(|w| w.set_rc48m_en(false)),
        Sysclk::Exth => backend::modify_sysctrl1(|w| w.set_exth_en(false)),
        Sysclk::Rcl => backend::modify_sysctrl0(|w| w.set_rcl_en(false)),
        Sysclk::Xtl => {
            // XTL_ALWAYS_ON 置位时 XTL_EN 不可清零，先解除。
            //
            // 仅在 XTL/EXTL 确实处于使能态时才动这两个位：复位默认
            // XTL_ALWAYS_ON = 1（RM 6.6.3 复位值 0x0000_0008），XTL 从未
            // 使能时把它清成 0 属于未声明的副作用，会改变芯片的复位态
            // 语义（例如应用随后自行置位 XTL_ALWAYS_ON 的前提）。
            if backend::read_sysctrl0().xtl_en() || backend::read_sysctrl1().extl_en() {
                backend::modify_sysctrl1(|w| {
                    w.set_xtl_always_on(false);
                    w.set_extl_en(false);
                });
                backend::modify_sysctrl0(|w| w.set_xtl_en(false));
            }
        }
    }
}

/// 按配置初始化 HC32L021 时钟树，可重复调用。
///
/// 流程按 RM 6.2.2.1 标准切换流程：切换前按新旧 HCLK 中较高者设置
/// FLASH 等待周期（覆盖"升频先配、降频后配"两种情形），装载并使能
/// RC48M 作为安全中转源，再配置并使能目标源、切换 `CLKSW`、设置
/// `HCLK_PRS`，最后按新 HCLK 复位 FLASH 等待周期并关闭不再使用的源。
///
/// RC48M 档位变化会立刻改变当前系统时钟（RM 6.2.2.2），因此 FLASH
/// 等待周期必须在写 RC48M_CR 之前按较高频率设置。
/// `rcl` 为 Some 时也会独立开启 RCL；重新配置时请继续保留该选项，
/// 否则不作为系统时钟的 RCL 会被关闭。相同档位且稳定时不重载；更换
/// 档位时，RTC 是否连续计数手册未说明。
///
/// # Panics
///
/// `sys` 指定的源未在配置中提供、等待稳定超时，或配置过程中重入。
pub fn init(config: &Config) {
    let _guard = ClockConfigGuard::acquire();
    let (sys, hclk) = configured_frequencies(config);
    let old = super::clocks();
    let target = config.sys;

    // 切换前按较高频率设置 FLASH 等待周期（RM 6.2.1）。
    //
    // RC48M 校准字在切换 CLKSW 之前写入：若当前源就是 RC48M（复位默认，
    // RM 6.6.2 复位值 0x0000_8001），HCLK 会立刻变成新档位经当前
    // HCLK_PRS 分频后的频率（RM 6.2.2.2），所以这个中转频率也必须计入
    // 最大值，否则会先用 0 个等待周期跑在 48 MHz 上（RM 4.2.2 要求
    // >24 MHz 时 WAIT = 1）。
    let busy_hclk = old.hclk.0.max(hclk.0).max(transit_hclk(config));
    backend::set_flash_wait(flash_wait(busy_hclk));

    // RC48M 始终装载目标档位并保持使能，作为切换中转源。
    enable_source(
        config,
        Sysclk::Rc48m,
        busy_hclk,
        current_hclk_for_rc48m_wait(config),
    );
    // 无条件先回到 RC48M：target == Rc48m 时这就是最终切换；否则它是
    // 通往目标源的中转。跳过这一步会让 CLKSW 停留在旧源上，与下面
    // store_clocks 写入的频率快照不一致。
    if backend::read_sysctrl0().clksw() != Sysclk::Rc48m.encode() {
        backend::modify_sysctrl0(|w| w.set_clksw(Sysclk::Rc48m.encode()));
    }
    if target != Sysclk::Rc48m {
        enable_source(config, target, busy_hclk, transit_hclk(config));
        backend::modify_sysctrl0(|w| w.set_clksw(target.encode()));
    }

    backend::modify_sysctrl0(|w| w.set_hclk_prs(config.hclk_pre as u8));
    backend::set_flash_wait(flash_wait(hclk.0));

    // RCL 也是 RTC 等外设的独立时钟；即使不作为系统时钟也要启动。
    if target != Sysclk::Rcl && config.rcl.is_some() {
        enable_source(config, Sysclk::Rcl, hclk.0, hclk.0);
    }
    RCL_FREQUENCY.store(config.rcl.map(rcl_code).unwrap_or(0), Ordering::Relaxed);

    // 关闭不再使用的源；RC48M 保留使能（复位默认源，重新配置时钟时的
    // 中转源，RM 6.1.2.1 建议休眠前切回 RC48M）。
    if target != Sysclk::Exth && config.exth.is_none() {
        disable_source(Sysclk::Exth);
    }
    if target != Sysclk::Rcl && config.rcl.is_none() {
        disable_source(Sysclk::Rcl);
    }
    if target != Sysclk::Xtl && config.xtl.is_none() {
        disable_source(Sysclk::Xtl);
    }

    super::store_clocks(Clocks {
        sys,
        hclk,
        pclk: hclk,
    });
}

/// 默认时钟初始化（对齐厂商 `SystemInit` 的时钟相关动作）。
///
/// Rust 启动路径不执行厂商启动代码，本函数补齐其中的时钟动作：装载
/// RC48M 4 MHz 出厂校准字（flash 0x0010_07BC，RM 6.1.2.1/6.6.5）。
/// 装载后系统时钟保持复位默认：RC48M 4 MHz、不分频，HCLK = 4 MHz，
/// 与 [`super::clocks`] 的默认快照一致。
///
/// 厂商 `SystemInit` 另把 FLASH_CR.RO 置 1（整片只读）并配置 SysTick，
/// 两者都不属于时钟路径：前者会让后续 FLASH 擦写驱动需要先解除只读，
/// 后者由 `cortex-m-rt` 与应用侧的延时实现负责，这里都不复现。
pub fn init_default() {
    backend::write_rc48m_cr(Rc48mFreq::Mhz4.trim_word());
}

// ---------------------------------------------------------------------------
// 运行期单项开关
// ---------------------------------------------------------------------------

/// 深度休眠唤醒后是否强制使用 RC48M（SYSCTRL0.WAKEUP_BYRC48M，RM 6.6.2
/// 位 15，复位值 1）。
pub fn set_wakeup_by_rc48m(enable: bool) {
    backend::modify_sysctrl0(|w| w.set_wakeup_byrc48m(enable));
}

/// SWD 引脚（PA13/SWDIO、PA14/SWCLK）改作 GPIO（SYSCTRL1.SWD_USE_IO，
/// RM 6.6.3 位 8；0 = SWD 端口，1 = GPIO 端口）。
///
/// 复位默认 PA13/PA14 为数字输入 + 内部上拉（PAADS 复位值 0x0000_93FF、
/// PAPU 复位值 0x0000_6C00），作普通 GPIO 前须置本位。
pub fn set_swd_pin_gpio(enable: bool) {
    backend::modify_sysctrl1(|w| w.set_swd_use_io(enable));
}

/// XTL 高级使能（SYSCTRL1.XTL_ALWAYS_ON，RM 6.6.3 位 3，复位值 1）。
///
/// 置 1 后 `SYSCTRL0.XTL_EN` 只可置位不可清零。
pub fn set_xtl_always_on(enable: bool) {
    backend::modify_sysctrl1(|w| w.set_xtl_always_on(enable));
}

// ---------------------------------------------------------------------------
// 外设门控
// ---------------------------------------------------------------------------

/// 外设时钟门控位（PERI_CLKEN0/PERI_CLKEN1，RM 6.6.9/6.6.10）。
///
/// 两个寄存器都不在 SYSCTRL2 解锁范围内，读-改-写直接操作；复位值
/// 含置位的保留位，因此只用读-改-写、不整字写。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PeripheralGate {
    Lpuart0,
    Lpuart1,
    Spi,
    Atim3,
    Iwdt,
    Adc,
    Vc,
    Trng,
    Rtc,
    Gpio,
    Hsi2c,
    Flash,
    Ctim0,
    Ctim1,
    Ctrim,
}

/// 设置外设时钟门控。
///
/// 读取-修改-写回非原子；中断处理器同时操作门控时需调用方加临界区。
pub fn enable_peripheral(gate: PeripheralGate, enable: bool) {
    match gate {
        PeripheralGate::Ctim0 => backend::modify_peri_clken1(|w| w.set_ctim0_en(enable)),
        PeripheralGate::Ctim1 => backend::modify_peri_clken1(|w| w.set_ctim1_en(enable)),
        PeripheralGate::Ctrim => backend::modify_peri_clken1(|w| w.set_ctrim_en(enable)),
        PeripheralGate::Lpuart0 => backend::modify_peri_clken0(|w| w.set_lpuart0_en(enable)),
        PeripheralGate::Lpuart1 => backend::modify_peri_clken0(|w| w.set_lpuart1_en(enable)),
        PeripheralGate::Spi => backend::modify_peri_clken0(|w| w.set_spi_en(enable)),
        PeripheralGate::Atim3 => backend::modify_peri_clken0(|w| w.set_atim3_en(enable)),
        PeripheralGate::Iwdt => backend::modify_peri_clken0(|w| w.set_iwdt_en(enable)),
        PeripheralGate::Adc => backend::modify_peri_clken0(|w| w.set_adc_en(enable)),
        PeripheralGate::Vc => backend::modify_peri_clken0(|w| w.set_vc_en(enable)),
        PeripheralGate::Trng => backend::modify_peri_clken0(|w| w.set_trng_en(enable)),
        PeripheralGate::Rtc => backend::modify_peri_clken0(|w| w.set_rtc_en(enable)),
        PeripheralGate::Gpio => backend::modify_peri_clken0(|w| w.set_gpio_en(enable)),
        PeripheralGate::Hsi2c => backend::modify_peri_clken0(|w| w.set_hsi2c_en(enable)),
        PeripheralGate::Flash => backend::modify_peri_clken0(|w| w.set_flash_en(enable)),
    }
}

/// 查询外设时钟门控状态。
pub fn is_peripheral_enabled(gate: PeripheralGate) -> bool {
    match gate {
        PeripheralGate::Ctim0 => backend::read_peri_clken1().ctim0_en(),
        PeripheralGate::Ctim1 => backend::read_peri_clken1().ctim1_en(),
        PeripheralGate::Ctrim => backend::read_peri_clken1().ctrim_en(),
        PeripheralGate::Lpuart0 => backend::read_peri_clken0().lpuart0_en(),
        PeripheralGate::Lpuart1 => backend::read_peri_clken0().lpuart1_en(),
        PeripheralGate::Spi => backend::read_peri_clken0().spi_en(),
        PeripheralGate::Atim3 => backend::read_peri_clken0().atim3_en(),
        PeripheralGate::Iwdt => backend::read_peri_clken0().iwdt_en(),
        PeripheralGate::Adc => backend::read_peri_clken0().adc_en(),
        PeripheralGate::Vc => backend::read_peri_clken0().vc_en(),
        PeripheralGate::Trng => backend::read_peri_clken0().trng_en(),
        PeripheralGate::Rtc => backend::read_peri_clken0().rtc_en(),
        PeripheralGate::Gpio => backend::read_peri_clken0().gpio_en(),
        PeripheralGate::Hsi2c => backend::read_peri_clken0().hsi2c_en(),
        PeripheralGate::Flash => backend::read_peri_clken0().flash_en(),
    }
}

/// 打开 GPIO 外设时钟门控（PERI_CLKEN0.GPIO，位 28，复位为关），幂等。
///
/// 读取-修改-写回非原子：若中断处理器也会开关 GPIO 门控，需调用方自行
/// 用临界区保护。
pub(crate) fn enable_gpio() {
    if !backend::read_peri_clken0().gpio_en() {
        backend::modify_peri_clken0(|w| w.set_gpio_en(true));
    }
}
