//! HSI2C 通信电平选择：`GPIO_CTRL1.HSI2C_LSEL` 的两种设置。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：
//!
//! - PA02（第 3 脚，HSI2C_SDA，DS Rev1.20 表 3-2 的 **AF7**）→ 从机 SDA；
//! - PA11（第 16 脚，HSI2C_SCL，同表 AF6）→ 从机 SCL；
//! - **SDA 与 SCL 各经一只 4.7 kΩ 上拉电阻接 VCC**（RM 17.3.2）。
//!
//! 为什么必须用 PA02 + PA11：RM 7.3.8 写明「该功能**仅当 PA02 和
//! PA11 选择 HSI2C 功能时**支持」，换成 PA10 当 SDA 时 `HSI2C_LSEL`
//! 不起作用。
//!
//! 预期现象：LED（PA12，第 20 脚，低电平点亮）**亮 = `HSI2C_LSEL`
//! = 0（正常电平识别）**，**灭 = `HSI2C_LSEL` = 1（低电压电平识别）**；
//! 例程在两种设置之间反复切换并各做一次写事务，用示波器同时观察
//! SDA/SCL 的高电平与 `HSI2C_LSEL` 的效果。全部断言通过后 LED 熄灭
//! 并停机；任一断言失败时程序停机，LED 保持点亮。
//!
//! 手动与手册的冲突（已登记差异台账）：RM 7.3.8 说 `HSI2C_LSEL = 1`
//! 时「HSI2C 和 GPIO 的输入都按低电压电平识别」；DS Rev1.20 表 5-22
//! 的注 2 却说「该电平识别特性仅用于 I2C 通信，与 GPIO 端口输入
//! 特性无关」，并给出 `V_IH ≥ 0.7 × V_CAP`、`V_IL ≤ 0.3 × V_CAP`。
//! 驱动按 RM 的字面语义实现，本例程用来在 3.3 V 与 1.8 V 两种供电下
//! 实测电平识别窗口，判定两份手册谁对。
//!
//! 覆盖的审阅清单条目：B15（`HSI2C_LSEL` 与 DS 表 5-22 注 2 的冲突项，
//! 可选项）。
//!
//! 板测状态：**未板测**，电平识别窗口待上板用示波器实测。

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::delay::Delay;

use embedded_hal::i2c::{I2c, SevenBitAddress};

use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::hsi2c::{Config, Error, Hsi2c, Hsi2cPeri};
use hc32_ddl_hal::peripherals::{PA02, PA11};
use hc32_ddl_hal::{Config as HalConfig, clock, pac};

/// 从机地址。
const SLAVE: SevenBitAddress = 0x50;

/// 速率。
const BAUDRATE: u32 = 100_000;

/// 两种设置各重复的轮数。
const ROUNDS: u32 = 8;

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

    // safety: 单线程例程，`init()` 发放的同名单例已随上面的解构释放。
    let mut i2c = Hsi2c::new(
        unsafe { Hsi2cPeri::steal() },
        unsafe { PA11::steal() },
        unsafe { PA02::steal() },
        Config {
            baudrate: BAUDRATE,
            ..Config::default()
        },
    )
    .expect("HSI2C 应能配置");

    // 探测从机：没有从机时写事务会 NACK，不影响 `HSI2C_LSEL` 的验证。
    let slave_present = match i2c.write(SLAVE, &[0x00]) {
        Ok(()) => true,
        Err(Error::NoAcknowledge) => false,
        Err(other) => panic!("探测写失败（检查上拉电阻与从机接线）：{other:?}"),
    };
    if !slave_present {
        // 闪 3 次表示「未接从机」，随后仍继续验证 `HSI2C_LSEL`。
        blink(&mut led, &mut delay, 3);
    }

    for _ in 0..ROUNDS {
        // 设置 0：正常电平识别（LED 亮）。
        set_lsel(&mut i2c, false);
        assert_eq!(
            pac::GPIOAUX.ctrl1().read().hsi2c_lsel(),
            false,
            "GPIO_CTRL1.HSI2C_LSEL 应被清零"
        );
        led.set_low();
        transact(&mut i2c, slave_present);
        delay.delay_ms(200);

        // 设置 1：低电压电平识别（LED 灭）。
        set_lsel(&mut i2c, true);
        assert_eq!(
            pac::GPIOAUX.ctrl1().read().hsi2c_lsel(),
            true,
            "GPIO_CTRL1.HSI2C_LSEL 应被置位"
        );
        led.set_high();
        transact(&mut i2c, slave_present);
        delay.delay_ms(200);
    }

    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}

/// 设置 `GPIO_CTRL1.HSI2C_LSEL`（RM 7.3.8）。
fn set_lsel(i2c: &mut Hsi2c<'_>, enable: bool) {
    i2c.set_low_voltage_level(enable);
}

/// 做一次写事务；没有从机时允许 NACK。
fn transact(i2c: &mut Hsi2c<'_>, slave_present: bool) {
    match i2c.write(SLAVE, &[0x00]) {
        Ok(()) => assert!(slave_present, "有从机时写事务应成功"),
        Err(Error::NoAcknowledge) => assert!(!slave_present, "未接从机时应为 NACK"),
        Err(other) => panic!("写事务失败：{other:?}"),
    }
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
