//! 时钟档位复查：RC48M 4/6/32/48 MHz 下复查 I2C 速率与 UART 波特率。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：**无需任何外部接线**。
//! 例程只读取驱动算出的速率并与目标比对，不发起实际传输。
//! （PA10 第 15 脚 / PA11 第 16 脚会被临时配成 HSI2C 与 LPUART0
//! 的复用功能，但没有上拉电阻也没有从机，不会产生总线动作。）
//!
//! 预期现象：LED（PA12，第 20 脚，低电平点亮）常亮表示测试进行中，
//! 全部断言通过后熄灭；任一断言失败时程序停机，LED 保持点亮。
//!
//! 检查内容（RM 6.2.2.1 的运行期换频流程由 `clock::init` 完成）：
//!
//! - 逐档切换 RC48M（4 / 6 / 32 / 48 MHz）与 HCLK 分频（32 MHz 再
//!   二分得到 16 MHz），确认 `clock::clocks()` 报告的 HCLK/PCLK
//!   与标称一致（本系列没有独立的 PCLK 分频，PCLK = HCLK）；
//! - 每档下重建 HSI2C（100 kHz 与 400 kHz），核对 `baudrate()`
//!   与目标速率的偏差（RM 表 17-1：SCL 周期只能取整数倍）；
//! - 每档下重建 LPUART0（115200），核对 `baudrate()` 与 RM 15.3.4
//!   的量化公式 `f_SCLK / (4 × SCNT)` 完全一致，并给出相对偏差
//!   （PCLK 越低，量化误差越大）。
//!
//! 覆盖的审阅清单条目：B8（PCLK 变化后仍命中目标速率）、
//! C16（RC48M 四档切换后复查 UART 波特率与 I2C 速率）。
//!
//! 板测状态：**未板测**，各档实际频率与总线波形待上板实测。

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::delay::Delay;

use hc32_ddl_hal::clock::{self, HclkPrescaler, Rc48mFreq, Sysclk};
use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::hsi2c::{Config as Hsi2cConfig, Hsi2c, Hsi2cPeri};
use hc32_ddl_hal::lpuart::{Config as LpuartConfig, Lpuart, Lpuart0};
use hc32_ddl_hal::peripherals::{PA10, PA11};
use hc32_ddl_hal::{Config as HalConfig, pac};

/// 一组时钟档位：RC48M 频率、HCLK 分频与标称 HCLK。
const CLOCKS: &[(Rc48mFreq, HclkPrescaler, u32)] = &[
    (Rc48mFreq::Mhz4, HclkPrescaler::Div1, 4_000_000),
    (Rc48mFreq::Mhz6, HclkPrescaler::Div1, 6_000_000),
    (Rc48mFreq::Mhz32, HclkPrescaler::Div1, 32_000_000),
    (Rc48mFreq::Mhz32, HclkPrescaler::Div2, 16_000_000),
    (Rc48mFreq::Mhz48, HclkPrescaler::Div1, 48_000_000),
];

/// I2C 目标速率。
const I2C_BAUDS: &[u32] = &[100_000, 400_000];
/// UART 目标波特率。
const UART_BAUD: u32 = 115_200;

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(HalConfig::default());
    // 只取 LED 引脚，其余单例随 `..` 释放；HSI2C / LPUART0 与引脚
    // 统一用 `steal()` 重新取得，保证任一时刻只有一个持有者。
    let hc32_ddl_hal::peripherals::Peripherals { PA12, .. } = p;
    let mut led = Output::new(PA12, Level::High, Drive::High);
    let cp = unsafe { cortex_m::Peripherals::steal() };
    let mut delay = Delay::new(cp.SYST, clock::clocks().hclk.0);
    led.set_low();

    for &(rc48m, hclk_pre, expected_hclk) in CLOCKS {
        // 运行期换频（RM 6.2.2.1）：由 `clock::init` 完成切换、
        // 出厂校准字装载与 FLASH 等待周期设置。
        clock::init(&clock::Config {
            sys: Sysclk::Rc48m,
            rc48m,
            hclk_pre,
            ..Default::default()
        });

        let clocks = clock::clocks();
        assert_eq!(
            clocks.hclk.0, expected_hclk,
            "RC48M {rc48m:?} + {hclk_pre:?} 的 HCLK 应为 {expected_hclk}"
        );
        assert_eq!(
            clocks.pclk.0, expected_hclk,
            "本系列没有独立 PCLK 分频，PCLK 应等于 HCLK"
        );

        // I2C 速率复查。
        for &baud in I2C_BAUDS {
            // safety: 单线程例程，上一个实例已析构。
            let i2c = Hsi2c::new(
                unsafe { Hsi2cPeri::steal() },
                unsafe { PA11::steal() },
                unsafe { PA10::steal() },
                Hsi2cConfig {
                    baudrate: baud,
                    ..Hsi2cConfig::default()
                },
            )
            .expect("该时钟下应能配置该 I2C 速率");
            let actual = i2c.baudrate();
            let error = (actual as i64 - baud as i64).abs() * 10_000 / baud as i64;
            assert!(
                error <= 300,
                "HCLK {expected_hclk} 下 I2C 目标 {baud} 的偏差应小于 3%，实际 {actual}"
            );
        }

        // UART 波特率复查：结果应与 RM 15.3.4 的量化公式完全一致。
        // safety: 单线程例程，上一个实例已析构。
        let uart = Lpuart::new(
            unsafe { Lpuart0::steal() },
            unsafe { PA11::steal() },
            unsafe { PA10::steal() },
            LpuartConfig {
                baudrate: UART_BAUD,
                ..LpuartConfig::default()
            },
        )
        .expect("该时钟下应能配置该波特率");
        let actual = uart.baudrate();
        let expect = quantize_uart(expected_hclk, UART_BAUD);
        assert_eq!(
            actual, expect,
            "HCLK {expected_hclk} 下 UART 波特率应为 {expect}，实际 {actual}"
        );
        // 量化误差上界：SCNT 取整带来的相对误差不超过 1/(2×SCNT)。
        let scnt = pac::LPUART0.scnt().read().scnt() as i64;
        let rel = (actual as i64 - UART_BAUD as i64).abs() * 10_000 / UART_BAUD as i64;
        assert!(
            rel <= 10_000 / (2 * scnt) + 1,
            "HCLK {expected_hclk} 下 UART 相对偏差 {rel}‰ 超出量化上界"
        );
    }

    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}

/// 按 RM 15.3.4 的量化公式算实际波特率。
///
/// 驱动固定 `SCON.OVER = 4`（RM 15.5.3 编码 0b10），
/// `SCNT = round(f_SCLK / (4 × 波特率))`，实际波特率 = `f_SCLK / (4 × SCNT)`。
fn quantize_uart(pclk: u32, baud: u32) -> u32 {
    let denom = 4 * baud;
    let scnt = (pclk + denom / 2) / denom;
    pclk / (4 * scnt)
}
