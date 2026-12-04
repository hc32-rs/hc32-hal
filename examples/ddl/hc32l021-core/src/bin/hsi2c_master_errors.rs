//! HSI2C 主机错误路径：NACK、引脚低超时、软件超时与错误恢复。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：
//!
//! - PA10（第 15 脚，HSI2C_SDA，DS Rev1.20 表 3-2 的 AF6）→ 从机 SDA；
//! - PA11（第 16 脚，HSI2C_SCL，同表 AF6）→ 从机 SCL；
//! - **SDA 与 SCL 各经一只 4.7 kΩ 上拉电阻接 VCC**（RM 17.3.2）。
//!
//! 本例程分两段，第二段需要按提示临时短接一根线：
//!
//! 1. **不应答 → `Err(NoAcknowledge)`**：对地址 0x2B 发起写。该地址
//!    上不应有从机，于是地址阶段收到 NACK，驱动返回
//!    `Err(NoAcknowledge)`（RM 17.3.3.5）。随后检查错误恢复：主机
//!    状态寄存器 `MSR.NDF` 应已被清掉，且 `MCCR0` 的时序字段应已
//!    重新下发（软件复位会清掉除 `MCR` 外的全部主机寄存器，
//!    RM 17.5.2），否则下一次事务无法正常发起。
//! 2. **总线被拉低**：LED 连闪 5 次后有 5 秒时间，请把 **SDA
//!    （PA10，第 15 脚）短接到 GND**。随后：
//!    - `pin_low = 0`（引脚低超时功能被禁用，RM 17.5.8）时，
//!      总线一直不空闲，诊断完全由软件超时承担，应返回
//!      `Err(Timeout)`；
//!    - `pin_low = 64`（非 0 时同时置 `MCFGR1.TIMECFG`，SCL 与 SDA
//!      都纳入监视，RM 17.3.3.5）时，应返回 `Err(PinLowTimeout)`。
//!
//! 预期现象：LED（PA12，第 20 脚，低电平点亮）常亮表示测试进行中；
//! 全部断言通过后熄灭；任一断言失败时程序停机，LED 保持点亮。
//!
//! 覆盖的审阅清单条目：B11（NACK / 引脚低超时 / 软件超时）、
//! B12（NACK 后的错误恢复）。
//!
//! 板测状态：**未板测**，三条错误路径待上板实测。

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::delay::Delay;

use embedded_hal::i2c::{I2c, SevenBitAddress};

use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::hsi2c::{Config, Error, Hsi2c, Hsi2cPeri};
use hc32_ddl_hal::peripherals::{PA10, PA11};
use hc32_ddl_hal::{Config as HalConfig, clock, pac};

/// 用来触发 NACK 的地址（该地址上不应有从机）。
const UNUSED: SevenBitAddress = 0x2B;

/// 速率。
const BAUDRATE: u32 = 100_000;

/// 引脚低超时的取值（`MCFGR3.PINLOW`，非 0 才启用该功能）。
const PIN_LOW: u16 = 64;

/// 提示用户短接 SDA 到 GND 后等待的时间。
const PROMPT_WAIT_MS: u32 = 5_000;

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(HalConfig::default());
    // 只取 LED 引脚，其余单例随 `..` 释放；HSI2C 与引脚统一用
    // `steal()` 重新取得，保证任一时刻只有一个持有者。
    let hc32_ddl_hal::peripherals::Peripherals { PA12, .. } = p;
    let mut led = Output::new(PA12, Level::High, Drive::High);
    let cp = unsafe { cortex_m::Peripherals::steal() };
    let mut delay = Delay::new(cp.SYST, clock::clocks().hclk.0);
    led.set_low();

    // 第 1 段：不应答。
    check_no_acknowledge();

    // 第 2 段：总线被拉低。先提示用户接线。
    blink(&mut led, &mut delay, 5);
    delay.delay_ms(PROMPT_WAIT_MS);

    // 2a) 引脚低超时功能关闭 → 软件超时。
    {
        let mut i2c = new_hsi2c(0);
        let result = i2c.write(UNUSED, &[0x00]);
        assert!(
            matches!(result, Err(Error::Timeout)),
            "总线被拉低且引脚低超时关闭时应返回 Err(Timeout)，实际 {result:?}"
        );
        // 错误恢复：标志应已清掉、时序应已重新下发。
        assert_recovered();
    }

    // 2b) 引脚低超时功能打开 → 引脚低超时错误。
    {
        let mut i2c = new_hsi2c(PIN_LOW);
        assert_eq!(
            pac::HSI2C.mcfgr3().read().pinlow(),
            PIN_LOW,
            "MCFGR3.PINLOW 应按配置下发"
        );
        let result = i2c.write(UNUSED, &[0x00]);
        assert!(
            matches!(result, Err(Error::PinLowTimeout)),
            "总线被拉低且启用引脚低超时时应返回 Err(PinLowTimeout)，实际 {result:?}"
        );
        assert_recovered();
    }

    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}

/// 不应答路径：地址阶段收到 NACK。
fn check_no_acknowledge() {
    let mut i2c = new_hsi2c(0);
    let result = i2c.write(UNUSED, &[0x00]);
    assert!(
        matches!(result, Err(Error::NoAcknowledge)),
        "无从机应答时应返回 Err(NoAcknowledge)，实际 {result:?}"
    );
    assert_recovered();
}

/// 检查错误恢复：主机标志已清、时序寄存器已重新下发。
///
/// 驱动的错误路径会软件复位主机并重新下发时序（RM 17.3.3.5 要求
/// 用 `MCR.RST` 终止当前命令；RM 17.5.2 复位会清掉除 `MCR` 外的
/// 全部主机寄存器，因此必须重新下发 `MCCR0`）。
fn assert_recovered() {
    let msr = pac::HSI2C.msr().read();
    assert!(!msr.ndf(), "错误恢复后 MSR.NDF 应已清除");
    assert!(!msr.pltf(), "错误恢复后 MSR.PLTF 应已清除");
    assert!(!msr.alf(), "错误恢复后 MSR.ALF 应已清除");

    let mccr0 = pac::HSI2C.mccr0().read();
    assert!(
        mccr0.clklo() != 0 && mccr0.clkhi() != 0,
        "错误恢复后 MCCR0 的时序应已重新下发（clklo={} clkhi={}）",
        mccr0.clklo(),
        mccr0.clkhi()
    );
}

/// 新建一个 HSI2C 主机实例（SCL = PA11，SDA = PA10）。
fn new_hsi2c(pin_low: u16) -> Hsi2c<'static> {
    // safety: 单线程例程，上一个实例已析构，同名单例没有第二个持有者。
    Hsi2c::new(
        unsafe { Hsi2cPeri::steal() },
        unsafe { PA11::steal() },
        unsafe { PA10::steal() },
        Config {
            baudrate: BAUDRATE,
            pin_low,
            ..Config::default()
        },
    )
    .expect("HSI2C 应能配置")
}

/// LED 连闪 n 次。
fn blink(led: &mut Output<'_>, delay: &mut Delay, n: u32) {
    for _ in 0..n {
        led.set_low();
        delay.delay_ms(200);
        led.set_high();
        delay.delay_ms(200);
    }
}
