//! HC32 DDL 系列微控制器的硬件抽象层。
//!
//! API 风格与代码组织参照 Embassy STM32 HAL，寄存器语义以小华半导体的
//! DS/RM 手册与 DDL SDK 为准。使用入口：
//!
//! ```no_run
//! let p = hc32_ddl_hal::init(hc32_ddl_hal::Config::default());
//! let mut led = hc32_ddl_hal::gpio::Output::new(
//!     p.P14,
//!     hc32_ddl_hal::gpio::Level::High,
//!     hc32_ddl_hal::gpio::Drive::High,
//! );
//! ```
//!
//! 启用恰好一个芯片 feature（如 `hc32l110c6ua`、`hc32l136k8ta`、
//! `hc32f420katb`）选择目标型号。构建期由 build.rs 从该料号的 PAC 元数据
//! 读取外设实例的 `registers.kind` 与 `registers.version`，派生后端 cfg
//! （如 `gpio_ddl_v2`、`sysctrl_ddl_v2_2`）与实例 cfg（`peri_uart0` 等），
//! 据此开放驱动模块与 [`Peripherals`] 字段。应用只选完整料号，不感知
//! IP 后端。
//!
//! 时钟能力按型号开放：HC32L110、HC32L13x、HC32F420 与 HC32L021 的
//! [`Config::clock`] 可配置时钟树，不配置时保持各自复位默认 4 MHz；
//! L13x 支持 RCH/XTH/RCL/XTL/PLL，F420 支持 RCHCLKD/XTH/RCL/PLL 及
//! HCLK/PCLK0/PCLK1 分频，L021 支持 RC48M（4/6/32/48 MHz）/EXTH/RCL/
//! XTL 与 HCLK 分频（无 PLL、无 PCLK 分频）。
//!
//! HC32L021 只开放 PA 端口（PA00~PA15）：GPIOB 只有与 RESETB 复用的
//! PB00，RM 7.3.1 说明其固定为数字输入上拉，无法作为输出，因此不发放。该布局
//! 没有驱动能力寄存器（`Drive` 不产生寄存器效果）也没有下拉寄存器
//! （`Pull::Down` 会 panic）。

#![no_std]
// 零料号：所有驱动模块都被 cfg 关闭，死代码警告无意义。
#![cfg_attr(not(feature = "_chip-selected"), allow(unused))]

// 零料号：所有驱动模块都被 cfg 关闭，此诊断是唯一输出。
#[cfg(not(feature = "_chip-selected"))]
compile_error!(
    "hc32-ddl-hal: 请启用恰好一个芯片 feature，例如 hc32-ddl-hal = { features = [\"hc32l110c6ua\"] }"
);

// 当前芯片的寄存器访问层：料号 feature 激活 metapac 后按需重导出。
#[cfg(feature = "_chip-selected")]
pub use hc32_metapac as pac;

// 驱动模块按后端 cfg 开放：`<kind>_<version>` 与 `peri_<实例>` 均由
// build.rs 从当前料号的 PAC 元数据派生，GPIO 与 SYSCTRL 独立选择后端
// （AGENTS.md「从具体型号选择驱动」）。组合依赖在 build.rs 的
// DRIVER_BACKENDS 核对后才会发出对应后端 cfg。
// - L110：sysctrl 驱动写晶振引脚（GPIO）与 FLASH 等待周期（FLASH），
//   三个实例 cfg 都在；
// - L13x：sysctrl 驱动使用 GPIO 晶振引脚、FLASH 等待周期和 PLL 所需
//   BGR；这些实例由后端依赖表与模块门控共同核对。
#[cfg(all(sysctrl_ddl_v2_2, peri_clock, peri_flash, peri_gpio))]
pub mod clock;
#[cfg(all(sysctrl_ddl_v3_1, peri_sysctrl, peri_gpio, peri_flash, peri_bgr))]
pub mod clock;
// F420：可配置时钟树需要 GPIOD（XTH 引脚）、FLASH（等待周期）与
// ADC0（PLL 的 BGR），默认路径也只使用这些已核对的实例。
#[cfg(all(sysctrl_ddl_v4, peri_sysctrl, peri_gpiod, peri_flash, peri_adc0))]
pub mod clock;
// HC32L021：时钟树需要 SYSCTRL（sysctrl_ddl_v2_3）、FLASH（等待周期，
// flash_ddl_v1）与 GPIOA（EXTH/EXTL 输入引脚，gpio_ddl_v3_2）。
#[cfg(all(sysctrl_ddl_v2_3, peri_sysctrl, peri_gpioa, peri_flash))]
pub mod clock;
#[cfg(all(gpio_ddl_v2, sysctrl_ddl_v2_2, peri_gpio))]
pub mod gpio;
#[cfg(all(gpio_ddl_v3_3, sysctrl_ddl_v3_1, peri_gpio))]
pub mod gpio;
// F420：gpio_ddl_v3_1 的发放已按实例核对 GPIOA~GPIOD 集合（build.rs
// 的 GPIO_DRIVER_BACKENDS）；门控经 sysctrl_ddl_v4。
#[cfg(all(
    gpio_ddl_v3_1,
    sysctrl_ddl_v4,
    peri_sysctrl,
    peri_gpioa,
    peri_gpiob,
    peri_gpioc,
    peri_gpiod
))]
pub mod gpio;
// HC32L021：只适配 PA 端口（gpio_ddl_v3_2），门控经 sysctrl_ddl_v2_3 的
// PERI_CLKEN0.GPIO。GPIOB（gpio_ddl_v1）只有与 RESETB 复用的 PB00，
// RM 7.3.1 说明其固定为数字输入上拉，不开放。
#[cfg(all(gpio_ddl_v3_2, sysctrl_ddl_v2_3, peri_sysctrl, peri_gpioa))]
pub mod gpio;

// 以下驱动还含 HC32L110 手写的实例单例与引脚复用表（PAC 元数据暂缺
// 引脚/复用数据），随家族 feature 一并门控；数据迁入元数据后仅凭料号
// feature 即可开放，见 AGENTS.md 的迁移说明。
#[cfg(all(
    feature = "hc32l110",
    feature = "_chip-selected",
    adt_ddl_v1,
    peri_adt0,
    peri_adt1,
    peri_adt2
))]
pub mod adt;
#[cfg(all(
    feature = "hc32l021",
    feature = "_chip-selected",
    atim_l021_mode0,
    sysctrl_ddl_v2_3,
    peri_atim3
))]
pub mod atim;
#[cfg(all(
    feature = "hc32l110",
    feature = "_chip-selected",
    bt_ddl_v1,
    peri_bt0,
    peri_bt1,
    peri_bt2
))]
pub mod bt;
#[cfg(all(
    feature = "hc32l021",
    feature = "_chip-selected",
    ctim_l021_basic,
    btim_ddl_v1,
    sysctrl_ddl_v2_3,
    peri_btim0,
    peri_btim1,
    peri_btim2,
    peri_btim3,
    peri_btim4,
    peri_btim5
))]
pub mod ctim;
#[cfg(all(
    feature = "hc32l021",
    feature = "_chip-selected",
    ctrim_ddl_v1_2,
    sysctrl_ddl_v2_3,
    peri_ctrim
))]
pub mod ctrim;
#[cfg(all(
    feature = "hc32l110",
    feature = "_chip-selected",
    lptim_ddl_v1,
    peri_lptimer
))]
pub mod lptim;
#[cfg(all(feature = "hc32l110", feature = "_chip-selected", pca_ddl_v1, peri_pca))]
pub mod pca;
// 模拟前端（ADC/VC/BGR）：L110 手写引脚映射随家族 feature 门控；ADC 构造
// 依赖 BGR（RM 24.1 注 3），VC 高偏置/内部参考依赖 BGR（RM 22.3，文档
// 约定）；BGR 与 ADC 共用 PERI_CLKEN.ADC 门控。
#[cfg(all(
    feature = "hc32l110",
    feature = "_chip-selected",
    adc_ddl_v4,
    bgr_ddl_v1,
    gpio_ddl_v2,
    peri_adc,
    peri_bgr,
    peri_gpio,
    sysctrl_ddl_v2_2
))]
pub mod adc;
#[cfg(all(
    feature = "hc32l110",
    feature = "_chip-selected",
    bgr_ddl_v1,
    peri_bgr,
    sysctrl_ddl_v2_2
))]
pub mod bgr;
#[cfg(all(
    feature = "hc32l110",
    feature = "_chip-selected",
    vc_ddl_v2_1,
    gpio_ddl_v2,
    peri_vc,
    peri_gpio,
    sysctrl_ddl_v2_2
))]
pub mod vc;
// HC32L021 的 VC（vc/ddl_v2_3）：每通道 CR0/CR1/CR2/SR + VC_TRIM，无共享
// 配置寄存器；门控经 SYSCTRL（PERI_CLKEN0.VC 位 17），引脚映射经 GPIOA。
#[cfg(all(
    feature = "hc32l021",
    feature = "_chip-selected",
    vc_ddl_v2_3,
    gpio_ddl_v3_2,
    peri_vc,
    sysctrl_ddl_v2_3
))]
pub mod vc;
// UART：波特率定时器占用 BT（RM 15.1/16.1）、引脚复用经 GPIO、门控
// 与频率经 SYSCTRL。
#[cfg(all(
    feature = "hc32l110",
    feature = "_chip-selected",
    uart_ddl_v1,
    lpuart_ddl_v1,
    bt_ddl_v1,
    gpio_ddl_v2,
    sysctrl_ddl_v2_2,
    peri_uart0,
    peri_uart1,
    peri_lpuart,
))]
pub mod uart;

// 纯寄存器驱动：无手写实例数据，仅按后端与实例 cfg 开放。CRC 的
// L13x 布局（crc_ddl_v2_1）与 AES（aes_ddl_v1）带实例单例，经
// Peripherals 发放；L110 布局（crc_ddl_v1）维持 steal() 入口。
#[cfg(all(aes_ddl_v1, peri_aes))]
pub mod aes;
#[cfg(all(clk_trim_ddl_v1, peri_clk_trim))]
pub mod clk_trim;
#[cfg(all(any(crc_ddl_v1, crc_ddl_v2_1), peri_crc))]
pub mod crc;
// FLASH：擦写/时序/保护寄存器为本外设自有（经 BYPASS 序列改写），门控
// 与容量经 SYSCTRL（依赖核对见 build.rs 的 DRIVER_BACKENDS）。两种布局
// （L110 ddl_v3、L021 ddl_v1）共用入口 flash/mod.rs，寄存器差异在
// flash/flash_v*.rs；无手写实例数据，与 crc_ddl_v1 一样维持 steal()
// 入口。与 clock 模块同款按后端分别声明：flash 驱动经 enable_peripheral
// 依赖 clock 模块，而 sysctrl 后端 cfg 的发放还要求 GPIO 等组合依赖齐全，
// 把 sysctrl cfg 写进门控即保证 clock 模块在本型号上必然可用（元数据级
// 的 DRIVER_BACKENDS 依赖核对不覆盖这一点）。
#[cfg(all(flash_ddl_v3, sysctrl_ddl_v2_2, peri_flash))]
pub mod flash;
#[cfg(all(flash_ddl_v1, sysctrl_ddl_v2_3, peri_flash))]
pub mod flash;
#[cfg(all(wdt_ddl_v1, peri_wdt))]
pub mod wdt;
// HC32L021 的 IWDT（iwdt/ddl_v1_2）：独立 RC10K 时钟的独立/窗口看门狗，
// KR 键值序列操作；门控经 SYSCTRL（PERI_CLKEN0.IWDT），溢出动作复位或
// 中断（NVIC #22）。纯寄存器驱动，与 L110 的 WDT（wdt/ddl_v1）是不同
// IP，故独立成模块。
#[cfg(all(
    feature = "hc32l021",
    feature = "_chip-selected",
    iwdt_ddl_v1_2,
    sysctrl_ddl_v2_3,
    peri_iwdt
))]
pub mod iwdt;
/// HC32L021 实时时钟与日历。
#[cfg(all(feature = "hc32l021", rtc_ddl_v2_1, sysctrl_ddl_v2_3, peri_rtc))]
pub mod rtc;
// HC32L021 的 TRNG（trng/ddl_v1）：真随机数发生器，无中断/引脚；
// 门控经 SYSCTRL（PERI_CLKEN0.TRNG，RM 21 章）。输出 64 位，
// DATA0 为低 32 位、DATA1 为高 32 位。
#[cfg(all(
    feature = "hc32l021",
    feature = "_chip-selected",
    trng_ddl_v1,
    sysctrl_ddl_v2_3,
    peri_trng
))]
pub mod trng;

// HC32L021 的 LPUART（lpuart/ddl_v4）：波特率发生器在 LPUART 内部
// （SCNT/BSEL/MODU，RM 15.3.4），不占用定时器；门控经 SYSCTRL
// （PERI_CLKEN0.LPUART0/1），引脚复用经 GPIOA（gpio_ddl_v3_2）。
// 与 HC32L110 的 `uart` 模块（LPUART `lpuart/ddl_v1`，波特率靠 BT
// 定时器）是不同 IP，故独立成模块。
#[cfg(all(
    feature = "hc32l021",
    feature = "_chip-selected",
    lpuart_ddl_v4,
    gpio_ddl_v3_2,
    sysctrl_ddl_v2_3,
    peri_lpuart0,
    peri_lpuart1
))]
pub mod lpuart;
// HC32L021 的 HSI2C（hsi2c/ddl_v1）：主机（阻塞轮询 + embedded-hal
// `I2c`）与从机（`hsi2c::slave`，单步/阻塞/中断开关）；门控经 SYSCTRL
// （PERI_CLKEN0.HSI2C），引脚复用经 GPIOA。
/// HC32L021 端口辅助功能。
#[cfg(all(
    feature = "hc32l021",
    feature = "_chip-selected",
    gpioaux_ddl_v1_3,
    gpio_ddl_v3_2,
    sysctrl_ddl_v2_3,
    peri_gpioaux
))]
pub mod gpioaux;
#[cfg(all(
    feature = "hc32l021",
    feature = "_chip-selected",
    hsi2c_ddl_v1,
    gpio_ddl_v3_2,
    sysctrl_ddl_v2_3,
    peri_hsi2c
))]
pub mod hsi2c;
// HC32L021 的 ADC（adc/ddl_v2）：SQR 扫描转换，不依赖 BGR（本系列没有
// BGR 外设）；门控经 SYSCTRL（PERI_CLKEN0.ADC），引脚映射 trait 经 GPIOA。
#[cfg(all(
    feature = "hc32l021",
    feature = "_chip-selected",
    adc_ddl_v2,
    gpio_ddl_v3_2,
    sysctrl_ddl_v2_3,
    peri_adc
))]
pub mod adc;

mod peripheral;
// 引脚单例与 Peripherals 集合当前按系列手写（PAC 元数据暂缺引脚
// 表），随家族 feature 门控；迁入元数据后按封装派生。
#[cfg(all(feature = "hc32l110", feature = "_chip-selected"))]
pub mod peripherals;
#[cfg(all(feature = "hc32l13x", feature = "_chip-selected"))]
pub mod peripherals;
#[cfg(all(feature = "hc32f420", feature = "_chip-selected"))]
pub mod peripherals;
#[cfg(all(feature = "hc32l021", feature = "_chip-selected"))]
pub mod peripherals;
mod time;
pub use time::Hertz;

#[cfg(all(feature = "hc32l110", feature = "_chip-selected"))]
use peripherals::Peripherals;
#[cfg(all(feature = "hc32l13x", feature = "_chip-selected"))]
use peripherals::Peripherals;
#[cfg(all(feature = "hc32f420", feature = "_chip-selected"))]
use peripherals::Peripherals;
#[cfg(all(feature = "hc32l021", feature = "_chip-selected"))]
use peripherals::Peripherals;

/// 初始化配置。
///
/// 仅开放 GPIO 等驱动、时钟模块未适配的型号没有 [`Config::clock`] 字段。
#[derive(Default)]
#[cfg(all(sysctrl_ddl_v2_2, feature = "_chip-selected"))]
pub struct Config {
    /// 时钟树配置。`None` = 保持复位默认（RCH 4 MHz，不分频）。
    pub clock: Option<clock::Config>,
}

/// HC32L13x 的初始化配置。
///
/// `clock = None` 保持既有默认路径（RCH 4 MHz，仅装载出厂 TRIM）；
/// 传入 [`clock::Config`] 可配置五个时钟源、PLL 与总线分频。
#[derive(Default)]
#[cfg(all(sysctrl_ddl_v3_1, feature = "_chip-selected"))]
pub struct Config {
    pub clock: Option<clock::Config>,
}

/// HC32F420 的初始化配置。
///
/// `clock = None` 保持既有默认路径（RCHCLKD 4 MHz，仅装载出厂 TRIM）；
/// 传入 [`clock::Config`] 可配置四个时钟源、PLL 与总线分频。
#[derive(Default)]
#[cfg(all(sysctrl_ddl_v4, feature = "_chip-selected"))]
pub struct Config {
    pub clock: Option<clock::Config>,
}

/// HC32L021 的初始化配置。
///
/// `clock = None` 时对齐厂商 `SystemInit` 的时钟动作（装载 RC48M 4 MHz
/// 出厂校准字），系统时钟保持复位默认 RC48M 4 MHz、不分频；传入
/// [`clock::Config`] 可配置 RC48M/EXTH/RCL/XTL 四个时钟源与 HCLK 分频。
#[derive(Default)]
#[cfg(all(sysctrl_ddl_v2_3, feature = "_chip-selected"))]
pub struct Config {
    pub clock: Option<clock::Config>,
}

/// 初始化 HAL，一次性发放全部外设单例。
///
/// 先在临界区内领取外设单例（第二次调用在改动任何硬件前 panic），成功
/// 后执行：HC32L110 配置了 [`Config::clock`] 时进行时钟树初始化
/// （RM 3.2.1 标准切换流程）；无论是否配置时钟，均按数据手册要求为
/// 16 引脚封装未引出的 P03/P32/P33/P34 使能上拉（方向寄存器复位值已
/// 为输入）。
#[cfg(all(feature = "hc32l110", feature = "_chip-selected"))]
pub fn init(config: Config) -> Peripherals {
    let peripherals = Peripherals::take();
    if let Some(clock) = &config.clock {
        clock::init(clock);
    }
    init_pins();
    peripherals
}

/// 初始化 HAL（HC32L13x），一次性发放全部外设单例。
///
/// `clock = Some(...)` 时先按时钟树配置初始化；`None` 时对齐厂商
/// `SystemInit`，装载 RCH/RCL 出厂 TRIM 并保持 RCH 4 MHz。随后按当前
/// 料号封装处理未引出脚（数字输入 + 上拉）。
#[cfg(all(feature = "hc32l13x", feature = "_chip-selected"))]
pub fn init(config: Config) -> Peripherals {
    let peripherals = Peripherals::take();
    if let Some(clock) = &config.clock {
        clock::init(clock);
    } else {
        clock::init_default();
    }
    init_pins();
    peripherals
}

/// 封装相关的引脚默认处理（HC32L110 手写引脚表）。
///
/// 未引出脚的上拉只适用于 16 引脚封装（TSSOP16/CSP16，`hc32l110-16pin`
/// 由 B 系列料号带出），按 DS 第 4 章表下注正向门控；20 引脚封装不做
/// 任何额外引脚处理。GPIO 门控经由当前型号的系统控制器打开。
#[cfg(all(feature = "hc32l110", feature = "_chip-selected"))]
fn init_pins() {
    #[cfg(feature = "hc32l110-16pin")]
    {
        // 16 引脚封装相对 TSSOP20 未引出的 IO 需设为输入并使能上拉
        // （DS 第 4 章表下注）。方向寄存器复位值为全输入，只补上拉。
        clock::enable_gpio();
        gpio::backend_pull_up_unbonded();
    }
}

/// 封装相关的引脚默认处理（HC32L13x，SDK `_HidePinInit` 同源）。
///
/// 除 64 引脚封装（K8TA，全部 IO 引出）外，各封装均有未引出 IO（见
/// `peripherals` 模块文档的封装差异表），按 `hc32l13x-<引脚数>pin`
/// 封装 feature 选择掩码；处理期间临时打开 GPIO 门控、结束后恢复原值
/// （SDK `_HidePinInit` 保存/恢复同做法）。
#[cfg(all(feature = "hc32l13x", feature = "_chip-selected"))]
fn init_pins() {
    // SDK `_HidePinInit`：保存 PERI_CLKEN → 置 GPIO 位 → 配未引出脚 →
    // 整写恢复。GPIO 门控复位为关（RM 3.5.9 复位值 0x8080_0000）。
    let saved = clock::sysctrl_v3_1::read_peri_clken();
    clock::enable_gpio();
    gpio::backend_pull_up_unbonded();
    clock::sysctrl_v3_1::write_peri_clken(saved);
}

/// 初始化 HAL（HC32F420），一次性发放全部外设单例。
///
/// `config.clock = None` 时保持复位默认 RCHCLKD 4 MHz，仅装载 RCH/RCL
/// 出厂 TRIM；提供时钟配置时按 RM 3.2 完成安全切换并更新频率快照。
/// LQFP64 封装无未引出脚处理，GPIO 门控在构造引脚时按端口打开。
#[cfg(all(feature = "hc32f420", feature = "_chip-selected"))]
pub fn init(config: Config) -> Peripherals {
    let peripherals = Peripherals::take();
    if let Some(clock) = &config.clock {
        clock::init(clock);
    } else {
        clock::init_default();
    }
    peripherals
}

/// 初始化 HAL（HC32L021），一次性发放全部外设单例。
///
/// `config.clock = None` 时对齐厂商 `SystemInit` 的时钟动作（装载 RC48M
/// 4 MHz 出厂校准字），系统时钟保持复位默认 RC48M 4 MHz、不分频；提供
/// 时钟配置时按 RM 6.2.2.1 完成切换并更新频率快照。
///
/// 本系列不做未引出脚处理：20 引脚封装引出全部 PA00~PA15；14 引脚封装
/// 未引出的 PA01/PA04~PA08/PA15 保持复位默认的模拟端口状态（`ADS` 复位
/// 值 0x0000_93FF），数字输入缓冲已断开，无需额外上拉。GPIO 门控
/// （`PERI_CLKEN0.GPIO`，复位为关）在构造引脚时打开。
#[cfg(all(feature = "hc32l021", feature = "_chip-selected"))]
pub fn init(config: Config) -> Peripherals {
    let peripherals = Peripherals::take();
    if let Some(clock) = &config.clock {
        clock::init(clock);
    } else {
        clock::init_default();
    }
    peripherals
}

/// HC32L021 SPI 主机驱动。
#[cfg(all(
    feature = "hc32l021",
    spi_ddl_v2_1,
    gpio_ddl_v3_2,
    sysctrl_ddl_v2_3,
    peri_spi
))]
pub mod spi;
