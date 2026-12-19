//! 编译期驱动选择：从当前料号的 PAC 元数据派生 rustc cfg。
//!
//! 料号 feature 经 `dep:hc32-metapac` 同时激活普通依赖（寄存器访问）
//! 与本构建依赖（`metadata` feature，仅元数据），`hc32-metapac/<料号>`
//! 转发到两侧，保证两边读到同一颗芯片。普通依赖侧生成 PAC 时
//! metapac 构建脚本也会做同源的唯一性检查。
//!
//! 发出的 cfg 分两类：
//!
//! - 后端 cfg `<kind>_<version>`：外设实例的 `registers.kind` 与完整
//!   `registers.version` 拼接，如 GPIO → `gpio_ddl_v2`、CLOCK →
//!   `sysctrl_ddl_v2_2`。同名外设可能对应多种寄存器布局，驱动按此
//!   选择 IP 后端（AGENTS.md「从具体型号选择驱动」）。
//! - 实例 cfg `peri_<小写实例名>`：芯片拥有该外设实例。
//!
//! GPIO 是多端口 IP，选择按实例核对（`GPIO_DRIVER_BACKENDS`）：所列
//! 端口实例须全部存在且 `registers` 为该 (kind, version)，门控依赖精确
//! 到 (实例名, 后端)，不把实例 A 的存在与实例 B 的版本拼成可用驱动。
//! 驱动模块与引脚单例引用同一批 cfg，使用一致的选择结果。
//!
//! 已出现在 PAC 中但尚未适配的 IP 不发后端 cfg，保持私有。零料号时
//! 构建依赖不激活，本脚本不引用元数据，lib.rs 的 `compile_error!`
//! 负责诊断；两个料号时在读取元数据前拦下，给出 HAL 自己的中文提示。

use std::env;

// 构建依赖与普通依赖由同一料号 feature 激活（dep:hc32-metapac）；
// 零料号时两侧都不存在，元数据读取整体 cfg 掉。
#[cfg(feature = "_chip-selected")]
use hc32_metapac::metadata::METADATA;

/// GPIO 驱动的实例级后端：`(端口实例集合, (kind, version), 组合依赖)`。
///
/// GPIO 是一个 IP 对应多个独立端口实例的外设（L110/L13x 的 `GPIO`
/// 汇集全部端口；HC32F420 起每个端口是独立实例 GPIOA…GPIOD）。选择
/// 按实例核对：所列端口实例须全部存在且 `registers` 均为该
/// (kind, version)，门控依赖精确到 (实例名, 后端 cfg)，避免把实例 A
/// 的存在与实例 B 的版本拼成可用驱动。驱动模块与 `Peripherals` 引脚
/// 字段引用同一批 `peri_gpio*` cfg，使用一致的选择结果。
///
/// 组合依赖（SYSCTRL 门控）按实际使用核对：
/// - ddl_v2（L110）：GPIO 门控位 PERI_CLKEN.GPIO（RM 3.5.8）；
/// - ddl_v3_3（L13x）：PERI_CLKEN.GPIO（RM 3.5.9）；
/// - ddl_v3_1（F420）：GPIOA~GPIOD 各占 SYSCTRL_AHBEN1 位 0~3
///   （RM 3.5.16）；GPIOAUX（MCO/PCLK 输出与定时器 ETR/CAP 复用选择）
///   不被普通数字 GPIO 依赖，不入表。
///
/// 后续接入的门控位于其他寄存器或需额外实例时在此补充。
const GPIO_DRIVER_BACKENDS: &[(&[&str], (&str, &str), &[(&str, &str)])] = &[
    (
        &["GPIO"],
        ("gpio", "ddl_v2"),
        &[("CLOCK", "sysctrl_ddl_v2_2")],
    ),
    (
        &["GPIO"],
        ("gpio", "ddl_v3_3"),
        &[("SYSCTRL", "sysctrl_ddl_v3_1")],
    ),
    (
        &["GPIOA", "GPIOB", "GPIOC", "GPIOD"],
        ("gpio", "ddl_v3_1"),
        &[("SYSCTRL", "sysctrl_ddl_v4")],
    ),
    // HC32L021：只适配 PA 端口（GPIOA = gpio/ddl_v3_2）。GPIOB 是
    // gpio/ddl_v1 布局，但本系列 PB 端口只有 PB00 一个引脚且与 RESETB
    // 复用，RM 7.3.1 说明其固定为数字输入上拉、寄存器表也没有
    // PBDIR/PBOUT/PBADS/PBPU/PBOD，驱动无法（也不应）把它配成输出，
    // 因此不纳入 GPIO 驱动集合。GPIOAUX（gpioaux/ddl_v1_3）只做
    // HSI2C 电平/红外极性、TCLK、CTIM/ATIM3 的 ETR 与捕获输入、端口
    // 输入滤波等辅助配置（本系列没有 MCO 输出），普通数字 GPIO 不依赖，
    // 不入表。
    (
        &["GPIOA"],
        ("gpio", "ddl_v3_2"),
        &[("SYSCTRL", "sysctrl_ddl_v2_3")],
    ),
];

/// HAL 已适配的驱动后端：`((kind, version), 组合依赖)`。
///
/// 组合依赖是驱动除自身寄存器外还需要的后端 cfg。按当前驱动代码核实：
/// - SYSCTRL（clock）ddl_v2_2：晶振引脚模拟模式经 GPIO 寄存器（L110
///   RM 3.1），FLASH 等待周期经 FLASH 寄存器（RM 3.2.1）；
/// - SYSCTRL ddl_v3_1（HC32L13x）：晶振引脚经 GPIO，FLASH_CR.WAIT 经
///   FLASH，PLL 启动依赖 BGR（与 ADC 共用 PERI_CLKEN.ADC 门控）；
/// - SYSCTRL ddl_v4（HC32F420）：晶振引脚经 GPIOD、FLASH_WAIT 经
///   FLASH，PLL 启动按 SDK 例程依赖 ADC0 的 BGR；
/// - BT/ADT/LPTIM/PCA：输出门控选择直接写 GPIO CTRLx（RM 9/11/12/13），
///   时钟门控与频率经 SYSCTRL；
/// - UART/LPUART：波特率定时器占用 BT（RM 15.1/16.1）、引脚复用经
///   GPIO、门控与频率经 SYSCTRL；
/// - LPUART（lpuart/ddl_v4）：波特率发生器在 LPUART 内部（SCNT/BSEL/
///   MODU），不占用定时器；引脚复用经 GPIO、门控经 SYSCTRL；
/// - HSI2C（hsi2c/ddl_v1）：主机与从机；引脚复用经 GPIO、门控经 SYSCTRL；
///   通信电平选择经 GPIOAUX（与 GPIOA 共用门控）；
/// - ADC（adc/ddl_v2，HC32L021）：SQR 扫描转换，不依赖 BGR（本系列没有
///   BGR 外设）；门控与频率快照经 SYSCTRL（PERI_CLKEN0.ADC），引脚映射
///   trait 经 GPIOA（gpio_ddl_v3_2）；
/// - CRC（两个布局）/AES/WDT/IWDT（iwdt/ddl_v1_2）/CLK_TRIM：仅
///   SYSCTRL 门控；
/// - FLASH ddl_v3：擦写时序/保护寄存器均为本外设自有，门控经 SYSCTRL；
/// - FLASH ddl_v1（HC32L021）：无擦写时序寄存器（时序硬件固定），保护
///   寄存器为本外设自有，门控经 SYSCTRL。
/// - ADC/VC/BGR（L110 模拟前端）：组合依赖含 BGR 的相互要求与 GPIO
///   引脚映射，直接在表内注释逐项说明；
///
/// 芯片拥有 IP 只说明寄存器布局，缺任一依赖的型号不开放该驱动。
/// GPIO 不在本表：按实例核对（[`GPIO_DRIVER_BACKENDS`]）。
const DRIVER_BACKENDS: &[((&str, &str), &[&str])] = &[
    (("sysctrl", "ddl_v2_2"), &["gpio_ddl_v2", "flash_ddl_v3"]),
    (("flash", "ddl_v3"), &["sysctrl_ddl_v2_2"]),
    // HC32L021 的 FLASH ddl_v1：擦写时序硬件固定（无 FLASH_Tx 寄存器），
    // 保护/模式寄存器（CR、SLOCK0）为本外设自有；门控经 SYSCTRL
    // （PERI_CLKEN0.FLASH，复位为开，SDK 依赖复位态，HAL 不依赖）。
    (("flash", "ddl_v1"), &["sysctrl_ddl_v2_3"]),
    (
        ("sysctrl", "ddl_v3_1"),
        &["gpio_ddl_v3_3", "flash_ddl_v3_2", "bgr_ddl_v1_1"],
    ),
    (
        ("sysctrl", "ddl_v4"),
        &["gpio_ddl_v3_1", "flash_ddl_v2", "adc_ddl_v3"],
    ),
    // HC32L021 的 SYSCTRL ddl_v2_3：FLASH 等待周期经 FLASH（flash_ddl_v1，
    // RM 4.2.2/4.2.3 的 BYPASS 写序列），EXTH/EXTL 外部时钟输入引脚
    // （PA11/PA07）经 GPIOA（gpio_ddl_v3_2，RM 6.1.2.3/6.1.2.4）。
    (("sysctrl", "ddl_v2_3"), &["gpio_ddl_v3_2", "flash_ddl_v1"]),
    (("bt", "ddl_v1"), &["gpio_ddl_v2", "sysctrl_ddl_v2_2"]),
    (("btim", "ddl_v1"), &["sysctrl_ddl_v2_3"]),
    (("ctrim", "ddl_v1_2"), &["sysctrl_ddl_v2_3"]),
    (("adt", "ddl_v1"), &["gpio_ddl_v2", "sysctrl_ddl_v2_2"]),
    (("lptim", "ddl_v1"), &["gpio_ddl_v2", "sysctrl_ddl_v2_2"]),
    (("pca", "ddl_v1"), &["gpio_ddl_v2", "sysctrl_ddl_v2_2"]),
    (
        ("uart", "ddl_v1"),
        &["bt_ddl_v1", "gpio_ddl_v2", "sysctrl_ddl_v2_2"],
    ),
    (
        ("lpuart", "ddl_v1"),
        &["bt_ddl_v1", "gpio_ddl_v2", "sysctrl_ddl_v2_2"],
    ),
    // HC32L021 的 LPUART（lpuart/ddl_v4）：波特率发生器在 LPUART 内部
    // （SCNT/BSEL/MODU，RM 15.3.4），不占用定时器（与 L110 的
    // lpuart/ddl_v1 不同 IP）；门控经 SYSCTRL（PERI_CLKEN0.LPUART0/1），
    // 引脚复用经 GPIOA（gpio_ddl_v3_2）。
    (("lpuart", "ddl_v4"), &["gpio_ddl_v3_2", "sysctrl_ddl_v2_3"]),
    // HC32L021 的 HSI2C（hsi2c/ddl_v1）：主机与从机；门控经 SYSCTRL
    // （PERI_CLKEN0.HSI2C），引脚复用经 GPIOA。
    (("hsi2c", "ddl_v1"), &["gpio_ddl_v3_2", "sysctrl_ddl_v2_3"]),
    // HC32L021 的 ADC（adc/ddl_v2）：SQR 扫描转换，不依赖 BGR（本系列
    // 没有 BGR 外设）；门控与频率快照经 SYSCTRL（PERI_CLKEN0.ADC），
    // 引脚映射 trait 经 GPIOA（gpio_ddl_v3_2）。
    (("adc", "ddl_v2"), &["gpio_ddl_v3_2", "sysctrl_ddl_v2_3"]),
    // GPIOAUX（gpioaux/ddl_v1_3）：端口辅助寄存器。HSI2C 通信电平选择
    // （GPIO_CTRL1.HSI2C_LSEL，RM 7.3.8）经此寄存器；GPIOAUX 与 GPIOA
    // 同基址、共用 PERI_CLKEN0.GPIO 门控，故组合依赖为 SYSCTRL。
    (("gpioaux", "ddl_v1_3"), &["sysctrl_ddl_v2_3"]),
    (("spi", "ddl_v2_1"), &["gpio_ddl_v3_2", "sysctrl_ddl_v2_3"]),
    (("crc", "ddl_v1"), &["sysctrl_ddl_v2_2"]),
    (("crc", "ddl_v2_1"), &["sysctrl_ddl_v3_1"]),
    (("aes", "ddl_v1"), &["sysctrl_ddl_v3_1"]),
    (("wdt", "ddl_v1"), &["sysctrl_ddl_v2_2"]),
    // HC32L021 的 IWDT（iwdt/ddl_v1_2）：独立 RC10K 时钟的独立/窗口
    // 看门狗，KR 键值序列操作；仅 SYSCTRL 门控（PERI_CLKEN0.IWDT）。
    (("iwdt", "ddl_v1_2"), &["sysctrl_ddl_v2_3"]),
    // HC32L021 的 TRNG（trng/ddl_v1）：真随机数发生器，无中断/引脚；
    // 仅 SYSCTRL 门控（PERI_CLKEN0.TRNG，RM 21 章）。
    (("trng", "ddl_v1"), &["sysctrl_ddl_v2_3"]),
    (("rtc", "ddl_v2_1"), &["sysctrl_ddl_v2_3"]),
    (("clk_trim", "ddl_v1"), &["sysctrl_ddl_v2_2"]),
    // ADC：门控经 SYSCTRL（PERI_CLKEN.ADC 与 BGR 共用一位），构造依赖
    // BGR（RM 24.1 注 3：使用 ADC 必须使能 BGR），引脚映射 trait 经 GPIO；
    // VC：门控经 SYSCTRL（PERI_CLKEN.VC 与 LVD 共用），输入/输出引脚
    // 映射 trait 经 GPIO；
    // BGR：与 ADC 共用 PERI_CLKEN.ADC 门控（RM 3.5.8/24.1 注 1）。
    (
        ("adc", "ddl_v4"),
        &["bgr_ddl_v1", "gpio_ddl_v2", "sysctrl_ddl_v2_2"],
    ),
    (("vc", "ddl_v2_1"), &["gpio_ddl_v2", "sysctrl_ddl_v2_2"]),
    // HC32L021 的 VC（vc/ddl_v2_3）：每通道 CR0/CR1/CR2/SR + VC_TRIM；
    // 门控经 SYSCTRL（PERI_CLKEN0.VC），输入/输出引脚映射经 GPIOA。
    (("vc", "ddl_v2_3"), &["gpio_ddl_v3_2", "sysctrl_ddl_v2_3"]),
    (("bgr", "ddl_v1"), &["sysctrl_ddl_v2_2"]),
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-check-cfg=cfg(ctim_l021_basic)");
    println!("cargo:rustc-check-cfg=cfg(ctim_l021_gtim)");
    println!("cargo:rustc-check-cfg=cfg(atim_l021_mode0)");

    // 无论是否选了料号，都先声明全部可能的 cfg 名，让零料号构建不产生
    // unexpected cfg 警告（Embassy 同款做法：declare all, enable some）。
    for ((kind, version), _) in DRIVER_BACKENDS {
        let cfg = format!("{kind}_{version}");
        println!("cargo:rustc-check-cfg=cfg({cfg})");
    }
    for (_, (kind, version), _) in GPIO_DRIVER_BACKENDS {
        let cfg = format!("{kind}_{version}");
        println!("cargo:rustc-check-cfg=cfg({cfg})");
    }
    // 驱动源码引用的实例 cfg 固定为 L110/L13x 的实例名；多端口 IP 的
    // 端口实例名（F420 的 GPIOA…GPIOD）一并列出（select_drivers 覆盖
    // 元数据中的全部实例）。
    for instance in [
        "peri_gpio",
        "peri_gpioa",
        "peri_gpiob",
        "peri_gpioc",
        "peri_gpiod",
        "peri_gpioaux",
        "peri_spi",
        "peri_clock",
        "peri_clock",
        "peri_flash",
        "peri_sysctrl",
        "peri_bgr",
        "peri_adc",
        "peri_adc0",
        "peri_vc",
        "peri_bt0",
        "peri_bt1",
        "peri_bt2",
        "peri_btim0",
        "peri_btim1",
        "peri_btim2",
        "peri_btim3",
        "peri_btim4",
        "peri_btim5",
        "peri_ctrim",
        "peri_atim3",
        "peri_lptimer",
        "peri_pca",
        "peri_adt0",
        "peri_adt1",
        "peri_adt2",
        "peri_uart0",
        "peri_uart1",
        "peri_lpuart",
        "peri_lpuart0",
        "peri_lpuart1",
        "peri_hsi2c",
        "peri_crc",
        "peri_aes",
        "peri_wdt",
        "peri_iwdt",
        "peri_trng",
        "peri_rtc",
        "peri_clk_trim",
    ] {
        println!("cargo:rustc-check-cfg=cfg({instance})");
    }

    // 与 metapac 构建脚本同源判断：HAL 料号 feature 以 CARGO_FEATURE_HC32
    // 开头。内部家族/封装 feature（hc32l110、hc32l110-full-pins、
    // hc32l13x-48pin 等）在 metapac 无同名芯片 feature，只选它们等于不选
    // 料号，需精确排除（不能按前缀排除：hc32l110b4pa、hc32l136k8ta 等
    // 真料号同样以 hc32l110/hc32l13x 开头）。
    const INTERNAL_FEATURES: &[&str] = &[
        "CARGO_FEATURE_HC32L110",
        "CARGO_FEATURE_HC32L110_16PIN",
        "CARGO_FEATURE_HC32L110_FULL_PINS",
        "CARGO_FEATURE_HC32L13X",
        "CARGO_FEATURE_HC32L13X_28PIN",
        "CARGO_FEATURE_HC32L13X_32PIN",
        "CARGO_FEATURE_HC32L13X_48PIN",
        "CARGO_FEATURE_HC32L13X_64PIN",
        "CARGO_FEATURE_HC32F420",
        "CARGO_FEATURE_HC32L021",
        "CARGO_FEATURE_HC32L021_14PIN",
        "CARGO_FEATURE_HC32L021_20PIN",
    ];
    let mut chip_features = env::vars().map(|(name, _)| name).filter(|name| {
        name.starts_with("CARGO_FEATURE_HC32") && !INTERNAL_FEATURES.contains(&name.as_str())
    });
    let chip_feature = chip_features.next();
    if chip_features.next().is_some() {
        panic!(
            "hc32-ddl-hal: 多个芯片 feature 同时启用；请只选择一个完整料号，\
             例如 hc32-ddl-hal = {{ features = [\"hc32l110c6ua\"] }}"
        );
    }

    // 零料号：构建依赖未激活，无法也不需要读元数据；lib.rs 的
    // compile_error! 负责诊断。
    let Some(chip_feature) = chip_feature else {
        return;
    };
    let feature_name = chip_feature
        .strip_prefix("CARGO_FEATURE_")
        .unwrap()
        .to_ascii_lowercase();

    #[cfg(feature = "_chip-selected")]
    select_drivers(feature_name, &METADATA);

    // 料号 feature 与构建依赖同时激活；hc32-metapac 缺失说明 Cargo.toml
    // 的料号 feature 表没有带 dep:hc32-metapac，构建期直接指出。
    #[cfg(not(feature = "_chip-selected"))]
    {
        let _ = feature_name;
        panic!(
            "hc32-ddl-hal: 料号 feature 未激活 hc32-metapac 构建依赖；请核对 Cargo.toml 料号 feature 表"
        );
    }
}

/// 按元数据发放驱动选择 cfg，见 [`main`] 的模块文档。
#[cfg(feature = "_chip-selected")]
fn select_drivers(feature_name: String, metadata: &hc32_metapac::metadata::Metadata) {
    // 元数据与选中 feature 必须指向同一颗芯片。metapac 侧同名 feature
    // 决定元数据，正常不会失配；失配说明 HAL 的料号 feature 表与
    // metapac 数据不同步，在这里比在驱动代码里出错更好定位。
    if !metadata.name.eq_ignore_ascii_case(&feature_name) {
        panic!(
            "hc32-ddl-hal: feature {feature_name} 对应 hc32-metapac 元数据中的 {}；\
             请核对 Cargo.toml 料号 feature 与 metapac 数据",
            metadata.name
        );
    }

    // 实例 cfg：芯片拥有该外设实例即开放，驱动按需引用。所有实例名
    // 先声明（零料号路径已在 main 声明过固定集合，这里覆盖元数据中的
    // 全部实例）。
    // MODE 拆分定时器的 views 共用物理实例的门控，不在此展开。
    for peripheral in metadata.peripherals {
        let instance_cfg = format!("peri_{}", peripheral.name.to_ascii_lowercase());
        println!("cargo:rustc-check-cfg=cfg({instance_cfg})");
        println!("cargo:rustc-cfg={instance_cfg}");
    }
    if metadata.peripherals.iter().any(|p| {
        p.name == "ATIM3"
            && p.views.iter().any(|v| {
                v.mode == "MODE0" && v.registers.kind == "atim" && v.registers.version == "ddl_v1_2"
            })
    }) && metadata.peripherals.iter().any(|p| {
        p.name == "SYSCTRL"
            && p.registers
                .as_ref()
                .is_some_and(|r| r.kind == "sysctrl" && r.version == "ddl_v2_3")
    }) {
        println!("cargo:rustc-cfg=atim_l021_mode0");
    }
    // CTIM 每组三个 BTIM 与 GTIM 共用所有权；逐个核对实例和布局。
    if ["BTIM0", "BTIM1", "BTIM2", "BTIM3", "BTIM4", "BTIM5"]
        .iter()
        .all(|name| {
            metadata.peripherals.iter().any(|p| {
                p.name == *name
                    && p.registers
                        .as_ref()
                        .is_some_and(|r| r.kind == "btim" && r.version == "ddl_v1")
            })
        })
        && metadata.peripherals.iter().any(|p| {
            p.name == "SYSCTRL"
                && p.registers
                    .as_ref()
                    .is_some_and(|r| r.kind == "sysctrl" && r.version == "ddl_v2_3")
        })
    {
        println!("cargo:rustc-cfg=ctim_l021_basic");
        if ["GTIM0", "GTIM1"].iter().all(|name| {
            metadata.peripherals.iter().any(|p| {
                p.name == *name
                    && p.registers
                        .as_ref()
                        .is_some_and(|r| r.kind == "gtim" && r.version == "ddl_v1_1")
            })
        }) {
            println!("cargo:rustc-cfg=ctim_l021_gtim");
        }
    }

    // 后端 cfg：只有驱动已适配的 kind_version 才开放，其余 IP（L110
    // 的 adc/i2c/spi 等）保持私有。芯片拥有多个同布局实例时
    // 只发一次。
    //
    // 组合依赖是对芯片外设清单的要求（如 sysctrl 驱动写晶振引脚的
    // GPIO 寄存器、FLASH 等待周期寄存器），按元数据核对；被依赖的
    // IP 本身未适配驱动时不发 cfg，驱动代码经 PAC 常量直接访问其
    // 寄存器，由所在模块的门控保证只在依赖齐全时编译。
    let mut emitted = Vec::new();
    for peripheral in metadata.peripherals {
        let Some(registers) = peripheral.registers.as_ref() else {
            continue;
        };
        let backend_cfg = format!("{}_{}", registers.kind, registers.version);
        if emitted.contains(&backend_cfg) {
            continue;
        }
        let Some((_, deps)) = DRIVER_BACKENDS
            .iter()
            .find(|((kind, version), _)| *kind == registers.kind && *version == registers.version)
        else {
            continue;
        };

        let missing: Vec<&str> = deps
            .iter()
            .copied()
            .filter(|dep| {
                !metadata.peripherals.iter().any(|p| {
                    p.registers
                        .as_ref()
                        .is_some_and(|r| format!("{}_{}", r.kind, r.version) == *dep)
                })
            })
            .collect();
        if missing.is_empty() {
            println!("cargo:rustc-check-cfg=cfg({backend_cfg})");
            println!("cargo:rustc-cfg={backend_cfg}");
            emitted.push(backend_cfg);
        } else {
            println!(
                "cargo:warning=hc32-ddl-hal: {} 的驱动 {} 需要的后端 {} 缺失，\
                 该驱动在本型号上不开放",
                metadata.name,
                backend_cfg,
                missing.join(", ")
            );
        }
    }

    // GPIO 后端：按实例核对。端口实例集合全部存在且均为已适配的
    // (kind, version) 时发放对应后端 cfg；门控依赖（SYSCTRL 系统控制
    // 器）精确匹配 (实例名, 后端 cfg)。芯片同时拥有多种已适配布局时
    // 按集合分别发放（同一颗芯片也可能有多种布局）。
    for (port_instances, (kind, version), deps) in GPIO_DRIVER_BACKENDS {
        let backend_cfg = format!("{kind}_{version}");
        // 集合内实例逐个核对 (实例名, kind, version)。全不命中是其他
        // 家族布局的正常情况，静默跳过；部分命中说明本型号拥有该布局
        // 的部分端口但集合不全（或版本混杂），告警且不发放，避免把
        // 实例 A 的存在与实例 B 的版本拼成可用驱动。
        let matched: Vec<&str> = port_instances
            .iter()
            .copied()
            .filter(|name| {
                metadata.peripherals.iter().any(|p| {
                    p.name == *name
                        && p.registers
                            .as_ref()
                            .is_some_and(|r| r.kind == *kind && r.version == *version)
                })
            })
            .collect();
        if matched.is_empty() {
            continue;
        }
        if matched.len() != port_instances.len() {
            let unmatched: Vec<&str> = port_instances
                .iter()
                .copied()
                .filter(|name| !matched.contains(name))
                .collect();
            println!(
                "cargo:warning=hc32-ddl-hal: {} 的端口实例 {} 缺失或不为 {} 布局，\
                 GPIO 驱动 {} 在本型号上不开放",
                metadata.name,
                unmatched.join("/"),
                backend_cfg,
                backend_cfg
            );
            continue;
        }
        let missing: Vec<String> = deps
            .iter()
            .filter(|(dep_name, dep_cfg)| {
                !metadata.peripherals.iter().any(|p| {
                    p.name == *dep_name
                        && p.registers
                            .as_ref()
                            .is_some_and(|r| format!("{}_{}", r.kind, r.version) == *dep_cfg)
                })
            })
            .map(|(dep_name, dep_cfg)| format!("{dep_name}({dep_cfg})"))
            .collect();
        if missing.is_empty() {
            // 实例 cfg 已在上方按“芯片拥有该实例”发放，这里补充后端 cfg。
            println!("cargo:rustc-check-cfg=cfg({backend_cfg})");
            println!("cargo:rustc-cfg={backend_cfg}");
        } else {
            println!(
                "cargo:warning=hc32-ddl-hal: {} 的 GPIO 驱动 {} 需要的门控实例 {} 缺失，\
                 该驱动在本型号上不开放",
                metadata.name,
                backend_cfg,
                missing.join(", ")
            );
        }
    }
}
