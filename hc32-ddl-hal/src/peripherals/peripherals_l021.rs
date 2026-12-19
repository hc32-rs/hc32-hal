//! HC32L021 引脚单例与外设集合。
//!
//! 结构与 [`super::peripherals_f420`] 一致：单一声明源（宏的 `pins` 段）
//! 派生引脚单例、`SealedPin::pin_id`（`(port, bit)`）与 `Peripherals`
//! 字段，发放集合在编译期与逐封装期望位掩码比对，防止门控漂移。引脚表
//! 迁入 PAC 元数据后由元数据按封装派生（AGENTS.md「从具体型号选择
//! 驱动」）。
//!
//! 本系列只有 PA00~PA15 十六个数字通用 IO（RM 7.1）。**不发放 PB00**：
//! 它与 RESETB 复用，RM 7.3.1 说明栏写明「PB00 固定为数字输入上拉状态」，
//! RM 7.5.2 寄存器表也只给出 PBIN 与中断寄存器（无 PBDIR/PBOUT/PBADS/
//! PBPU/PBOD），无法作为输出使用。
//!
//! 封装差异（DS Rev1.20 第 3 章引脚表）：
//!
//! | 封装 | 料号 | 引出的 PA 引脚 |
//! | --- | --- | --- |
//! | TSSOP20 / QFN20 | C8PB / C8UB | PA00~PA15 全部 16 个 |
//! | QFN14 | B8UB | PA00/PA02/PA03/PA09/PA10/PA11/PA12/PA13/PA14 共 9 个 |
//!
//! 三个封装都引出 PA12。
//!
//! 当前 HC32L021 适配了 GPIO（`gpio/ddl_v3_2`，仅 PA 端口）、SYSCTRL
//! 可配置时钟树（`sysctrl/ddl_v2_3`）、LPUART0/1（`lpuart/ddl_v4`）、
//! HSI2C（`hsi2c/ddl_v1`，主机与从机）、ADC（`adc/ddl_v2`，SQR 扫描
//! 转换）、VC（`vc/ddl_v2_3`，模拟电压比较器）与 TRNG（`trng/ddl_v1`，
//! 64 位真随机数）、CTIM 基本与通用定时、CTRIM 定时和 ATIM3 模式 0；
//! SPI 等实例的驱动后端未适配，
//! `Peripherals` 暂无对应字段，驱动逐个接入后按实例 cfg 增加。
//!
//! 专用脚使用条件（DS Rev1.20 第 3 章引脚表、RM 6.6.3/7.5.2）：
//!
//! - PA13/SWDIO、PA14/SWCLK：复位默认为 SWD 调试端口（`ADS` 复位值
//!   0x0000_93FF 的位 13/14 为 0 即数字端口，`PU` 复位值 0x0000_6C00
//!   的位 13/14 为 1 即内部上拉）。作普通 GPIO 前须置
//!   `SYSCTRL1.SWD_USE_IO`（[`crate::clock::set_swd_pin_gpio`]），否则
//!   调试接口仍占用这两个引脚；
//! - PA11/EXTH_IN：选择 `Sysclk::Exth` 时由时钟初始化接管为数字输入；
//! - PA06/XTLO、PA07/XTLI（PA07 复用 EXTL_IN）：选择 `Sysclk::Xtl` 时
//!   由时钟初始化接管（晶振模式两脚配为模拟端口，EXTL 模式 PA07 配为
//!   数字输入）；
//! - PA00~PA09、PA12、PA15 复位默认为模拟端口（`ADS` 复位值
//!   0x0000_93FF），驱动在构造引脚时清对应位。

// 引脚单例沿用手册引脚名（PA00 等）。
#![allow(non_snake_case)]

use crate::peripheral::{Peri, PeripheralType};

macro_rules! l021_peripherals {
    (
        pins {
            $(
                $(#[doc = $pin_doc:expr])*
                $pin:ident = ($port:literal, $bit:literal)
            ),* $(,)?
        }
    ) => {
        $(
            $(#[doc = $pin_doc])*
            #[allow(non_camel_case_types)]
            #[derive(Copy, Clone)]
            pub struct $pin { _private: () }

            $(#[doc = $pin_doc])*
            impl $pin {
                /// 直接取得该引脚，绕过 [`crate::init`] 的独占检查。
                ///
                /// # Safety
                ///
                /// 调用方须保证同一引脚不被两处同时持有。
                pub const unsafe fn steal() -> Peri<'static, Self> {
                    unsafe { Peri::new_unchecked(Self { _private: () }) }
                }
            }

            impl PeripheralType for $pin {}

            // 与 gpio 驱动模块使用同一选择结果：GPIO 后端未开放时引脚
            // 不实现 Pin（build.rs 的 GPIO_DRIVER_BACKENDS 已按实例核对
            // GPIOA 集合与 sysctrl_ddl_v2_3 门控依赖）。
            #[cfg(gpio_ddl_v3_2)]
            impl crate::gpio::SealedPin for $pin {
                fn pin_id(&self) -> crate::gpio::PinId {
                    crate::gpio::PinId::new($port, $bit)
                }
            }

            #[cfg(gpio_ddl_v3_2)]
            impl crate::gpio::Pin for $pin {}
        )*

        /// 外设集合：每字段是对应单例的独占引用。
        ///
        /// 引脚单例属于 GPIO 驱动（后端 `gpio_ddl_v3_2`，只服务 PA
        /// 端口）；外设单例由 build.rs 从 PAC 元数据派生的实例 cfg
        /// （`peri_<实例>`）与已适配的 IP 后端 cfg 共同门控。
        pub struct Peripherals {
            $(
                $(#[doc = $pin_doc])*
                pub $pin: Peri<'static, $pin>,
            )*
            /// SPI 主机外设。
            #[cfg(all(spi_ddl_v2_1, gpio_ddl_v3_2, sysctrl_ddl_v2_3, peri_spi))]
            pub SPI: Peri<'static, crate::spi::SpiPeri>,
            /// LPUART0（低功耗同步异步收发器 0，`lpuart/ddl_v4`）。
            ///
            /// 门控条件与 `crate::lpuart` 模块一致（本文件已由
            /// `feature = "hc32l021"` 门控，故此处不再重复该条件）。
            #[cfg(all(
                lpuart_ddl_v4,
                gpio_ddl_v3_2,
                sysctrl_ddl_v2_3,
                peri_lpuart0,
                peri_lpuart1
            ))]
            pub LPUART0: Peri<'static, crate::lpuart::Lpuart0>,
            /// LPUART1（低功耗同步异步收发器 1，`lpuart/ddl_v4`）。
            #[cfg(all(
                lpuart_ddl_v4,
                gpio_ddl_v3_2,
                sysctrl_ddl_v2_3,
                peri_lpuart0,
                peri_lpuart1
            ))]
            pub LPUART1: Peri<'static, crate::lpuart::Lpuart1>,
            /// GPIO 端口辅助功能。
            #[cfg(all(gpioaux_ddl_v1_3, gpio_ddl_v3_2, sysctrl_ddl_v2_3, peri_gpioaux))]
            pub GPIOAUX: Peri<'static, crate::gpioaux::GpioauxPeri>,
            /// HSI2C（高速集成电路总线，`hsi2c/ddl_v1`，主机与从机）。
            #[cfg(all(
                hsi2c_ddl_v1,
                gpio_ddl_v3_2,
                sysctrl_ddl_v2_3,
                peri_hsi2c
            ))]
            pub HSI2C: Peri<'static, crate::hsi2c::Hsi2cPeri>,
            /// ADC（模数转换器，`adc/ddl_v2`，SQR 扫描转换）。
            ///
            /// 门控条件与 `crate::adc` 模块一致。
            #[cfg(all(adc_ddl_v2, gpio_ddl_v3_2, sysctrl_ddl_v2_3, peri_adc))]
            pub ADC: Peri<'static, crate::adc::AdcPeri>,
            /// VC（模拟电压比较器，`vc/ddl_v2_3`，VC0/VC1 两个通道）。
            ///
            /// 门控条件与 `crate::vc` 模块一致。
            #[cfg(all(vc_ddl_v2_3, gpio_ddl_v3_2, sysctrl_ddl_v2_3, peri_vc))]
            pub VC: Peri<'static, crate::vc::VcPeri>,
            /// RTC 实时时钟。
            #[cfg(all(rtc_ddl_v2_1, sysctrl_ddl_v2_3, peri_rtc))]
            pub RTC: Peri<'static, crate::rtc::RtcPeri>,
            /// TRNG（真随机数发生器，`trng/ddl_v1`）。
            ///
            /// 门控条件与 `crate::trng` 模块一致。
            #[cfg(all(trng_ddl_v1, sysctrl_ddl_v2_3, peri_trng))]
            pub TRNG: Peri<'static, crate::trng::TrngPeri>,
            /// CTIM0：GTIM0 与 BTIM0/1/2 共享的物理定时器。
            #[cfg(all(ctim_l021_basic,
    btim_ddl_v1, sysctrl_ddl_v2_3, peri_btim0, peri_btim1, peri_btim2, peri_btim3, peri_btim4, peri_btim5))]
            pub CTIM0: Peri<'static, crate::ctim::Ctim0>,
            /// CTIM1：GTIM1 与 BTIM3/4/5 共享的物理定时器。
            #[cfg(all(ctim_l021_basic,
    btim_ddl_v1, sysctrl_ddl_v2_3, peri_btim0, peri_btim1, peri_btim2, peri_btim3, peri_btim4, peri_btim5))]
            pub CTIM1: Peri<'static, crate::ctim::Ctim1>,
            /// 时钟校准器及低功耗定时器，二者共享同一外设。
            #[cfg(all(ctrim_ddl_v1_2, sysctrl_ddl_v2_3, peri_ctrim))]
            pub CTRIM: Peri<'static, crate::ctrim::CtrimPeri>,
            /// 高级定时器 ATIM3，所有模式共享此单例。
            #[cfg(all(atim_l021_mode0, sysctrl_ddl_v2_3, peri_atim3))]
            pub ATIM3: Peri<'static, crate::atim::Atim3>,
        }

        impl Peripherals {
            /// 不经独占检查构造外设集合。
            ///
            /// # Safety
            ///
            /// 调用方须保证所有单例不被两处同时持有。
            pub unsafe fn steal() -> Self {
                unsafe {
                    Self {
                        $( $pin: $pin::steal(), )*
                        #[cfg(all(spi_ddl_v2_1, gpio_ddl_v3_2, sysctrl_ddl_v2_3, peri_spi))]
                        SPI: crate::spi::SpiPeri::steal(),
                        #[cfg(all(
                            lpuart_ddl_v4,
                            gpio_ddl_v3_2,
                            sysctrl_ddl_v2_3,
                            peri_lpuart0,
                            peri_lpuart1
                        ))]
                        LPUART0: crate::lpuart::Lpuart0::steal(),
                        #[cfg(all(
                            lpuart_ddl_v4,
                            gpio_ddl_v3_2,
                            sysctrl_ddl_v2_3,
                            peri_lpuart0,
                            peri_lpuart1
                        ))]
                        LPUART1: crate::lpuart::Lpuart1::steal(),
                        #[cfg(all(gpioaux_ddl_v1_3, gpio_ddl_v3_2, sysctrl_ddl_v2_3, peri_gpioaux))]
                        GPIOAUX: crate::gpioaux::GpioauxPeri::steal(),
                        #[cfg(all(
                            hsi2c_ddl_v1,
                            gpio_ddl_v3_2,
                            sysctrl_ddl_v2_3,
                            peri_hsi2c
                        ))]
                        HSI2C: crate::hsi2c::Hsi2cPeri::steal(),
                        #[cfg(all(adc_ddl_v2, gpio_ddl_v3_2, sysctrl_ddl_v2_3, peri_adc))]
                        ADC: crate::adc::AdcPeri::steal(),
                        #[cfg(all(vc_ddl_v2_3, gpio_ddl_v3_2, sysctrl_ddl_v2_3, peri_vc))]
                        VC: crate::vc::VcPeri::steal(),
                        #[cfg(all(rtc_ddl_v2_1, sysctrl_ddl_v2_3, peri_rtc))]
                        RTC: crate::rtc::RtcPeri::steal(),
                        #[cfg(all(trng_ddl_v1, sysctrl_ddl_v2_3, peri_trng))]
                        TRNG: crate::trng::TrngPeri::steal(),
                        #[cfg(all(ctim_l021_basic,
    btim_ddl_v1, sysctrl_ddl_v2_3, peri_btim0, peri_btim1, peri_btim2, peri_btim3, peri_btim4, peri_btim5))]
                        CTIM0: crate::ctim::Ctim0::steal(),
                        #[cfg(all(ctim_l021_basic,
    btim_ddl_v1, sysctrl_ddl_v2_3, peri_btim0, peri_btim1, peri_btim2, peri_btim3, peri_btim4, peri_btim5))]
                        CTIM1: crate::ctim::Ctim1::steal(),
                        #[cfg(all(ctrim_ddl_v1_2, sysctrl_ddl_v2_3, peri_ctrim))]
                        CTRIM: crate::ctrim::CtrimPeri::steal(),
                        #[cfg(all(atim_l021_mode0, sysctrl_ddl_v2_3, peri_atim3))]
                        ATIM3: crate::atim::Atim3::steal(),
                    }
                }
            }
        }

        /// 当前 cfg 组合下 PA 端口已发放引脚单例的位掩码（编译期按引脚
        /// 声明派生），供文件尾部的封装集合校验比对。
        const EMITTED_PIN_MASKS: [u16; 1] = {
            let mut masks = [0u16; 1];
            $(
                { masks[$port] |= 1u16 << $bit; }
            )*
            masks
        };
    };
}

// 20 引脚封装（C8PB TSSOP20、C8UB QFN20）：PA00~PA15 全部引出
// （DS Rev1.20 第 3 章引脚表的 TSSOP20/QFN20 列）。
#[cfg(feature = "hc32l021-20pin")]
l021_peripherals! {
    pins {
        /// 端口 PA 引脚（AIN0/VC0 模拟复用；复位默认为模拟端口）。
        PA00 = (0, 0),
        /// 端口 PA 引脚（VC1 模拟复用；复位默认为模拟端口）。
        PA01 = (0, 1),
        /// 端口 PA 引脚（AIN1/EXVREF 模拟复用；复位默认为模拟端口）。
        PA02 = (0, 2),
        /// 端口 PA 引脚（AIN2/LVD_IN0 模拟复用；复位默认为模拟端口）。
        PA03 = (0, 3),
        /// 端口 PA 引脚（复位默认为模拟端口）。
        PA04 = (0, 4),
        /// 端口 PA 引脚（AIN3 模拟复用；复位默认为模拟端口）。
        PA05 = (0, 5),
        /// 端口 PA 引脚，XTLO 晶振复用（时钟初始化可能接管，见模块文档）。
        PA06 = (0, 6),
        /// 端口 PA 引脚，XTLI/EXTL_IN 复用（时钟初始化可能接管，见模块文档）。
        PA07 = (0, 7),
        /// 端口 PA 引脚（VC0 模拟复用；复位默认为模拟端口）。
        PA08 = (0, 8),
        /// 端口 PA 引脚（AIN4 模拟复用；复位默认为模拟端口）。
        PA09 = (0, 9),
        /// 端口 PA 引脚（AIN5/VC1/LVD_IN1 模拟复用；复位默认为数字端口）。
        PA10 = (0, 10),
        /// 端口 PA 引脚，EXTH_IN 复用（AIN6 模拟复用；复位默认为数字端口）。
        PA11 = (0, 11),
        /// 端口 PA 引脚（AIN7/VC1 模拟复用；复位默认为模拟端口）。
        PA12 = (0, 12),
        /// 端口 PA 引脚，SWDIO 调试复用（复位默认调试端口，见模块文档）。
        PA13 = (0, 13),
        /// 端口 PA 引脚，SWCLK 调试复用（复位默认调试端口，见模块文档）。
        PA14 = (0, 14),
        /// 端口 PA 引脚（VC0 模拟复用；复位默认为模拟端口）。
        PA15 = (0, 15),
    }
}

// 14 引脚封装（B8UB QFN14）：只引出 PA00/PA02/PA03/PA09/PA10/PA11/
// PA12/PA13/PA14（DS Rev1.20 第 3 章引脚表的 QFN14 列）。
#[cfg(feature = "hc32l021-14pin")]
l021_peripherals! {
    pins {
        /// 端口 PA 引脚（AIN0/VC0 模拟复用；复位默认为模拟端口）。
        PA00 = (0, 0),
        /// 端口 PA 引脚（AIN1/EXVREF 模拟复用；复位默认为模拟端口）。
        PA02 = (0, 2),
        /// 端口 PA 引脚（AIN2/LVD_IN0 模拟复用；复位默认为模拟端口）。
        PA03 = (0, 3),
        /// 端口 PA 引脚（AIN4 模拟复用；复位默认为模拟端口）。
        PA09 = (0, 9),
        /// 端口 PA 引脚（AIN5/VC1/LVD_IN1 模拟复用；复位默认为数字端口）。
        PA10 = (0, 10),
        /// 端口 PA 引脚，EXTH_IN 复用（AIN6 模拟复用；复位默认为数字端口）。
        PA11 = (0, 11),
        /// 端口 PA 引脚（AIN7/VC1 模拟复用；复位默认为模拟端口）。
        PA12 = (0, 12),
        /// 端口 PA 引脚，SWDIO 调试复用（复位默认调试端口，见模块文档）。
        PA13 = (0, 13),
        /// 端口 PA 引脚，SWCLK 调试复用（复位默认调试端口，见模块文档）。
        PA14 = (0, 14),
    }
}

// 封装集合校验：期望发放的 PA 位掩码，逐位取自 DS Rev1.20 第 3 章引脚
// 表对应封装列（列内有引脚名的位为 1）。掩码是声明集合之外的独立校验
// 源：增删引脚单例时必须同步更新，否则编译报错。
#[cfg(feature = "hc32l021-20pin")]
const EXPECTED_PIN_MASKS: [u16; 1] = [0xFFFF];
#[cfg(feature = "hc32l021-14pin")]
const EXPECTED_PIN_MASKS: [u16; 1] = [0x7E0D];

const _: () = assert!(
    EMITTED_PIN_MASKS[0] == EXPECTED_PIN_MASKS[0],
    "hc32-ddl-hal: HC32L021 PA 引脚单例集合与所选封装的 DS Rev1.20 第 3 章引脚表引出集合不符，请核对 peripherals_l021.rs 的引脚声明",
);

/// 当前封装是否引出指定 PA 引脚（位号 0~15）。
///
/// 供时钟等按固定引脚号配置外设的模块做封装门控：例如 XTL 需要
/// PA06/PA07，而 QFN14（B8UB）不引出这两脚（DS Rev1.20 表 1.1 也不支持
/// XTL）。数据源与引脚单例集合相同（编译期派生），因此不会出现「发放了
/// 单例但这里说不存在」的不一致。
pub(crate) const fn has_pa_pin(bit: u8) -> bool {
    bit < 16 && EMITTED_PIN_MASKS[0] & (1u16 << bit) != 0
}

impl Peripherals {
    /// 以安全方式取得全部单例，第二次调用 panic。
    ///
    /// 独占检查与占用经 [`super::claim_peripherals`] 在 PRIMASK 临界区
    /// 内完成；[`crate::init`] 在改动任何硬件前先领取，重复初始化不会
    /// 先触碰外设。
    pub(crate) fn take() -> Self {
        super::claim_peripherals();
        // safety: claim_peripherals 保证这是唯一一次构造。
        unsafe { Self::steal() }
    }
}
