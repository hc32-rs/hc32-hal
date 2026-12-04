//! HSI2C 主机：7 位地址的 `write` / `read` / `write_read` / `transaction`。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：
//!
//! - PA10（第 15 脚，HSI2C_SDA，DS Rev1.20 表 3-2 的 AF6）→ 从机 SDA；
//! - PA11（第 16 脚，HSI2C_SCL，同表 AF6）→ 从机 SCL；
//! - **SDA 与 SCL 各经一只 4.7 kΩ 上拉电阻接 VCC**（RM 17.3.2：
//!   I2C 是线与总线，驱动只把引脚配成开漏输出，上拉必须外接）。
//!
//! 从机要求：7 位地址 0x50 的 I2C 从机（24C02 EEPROM 或任意带
//! 寄存器/存储的器件）。程序先做一次探测写：若从机不应答
//! （`Err(NoAcknowledge)`），LED 闪 3 次表示「未接从机，后续检查
//! 跳过」，程序停在此状态等待复位。
//!
//! 预期现象：
//!
//! - LED（PA12，第 20 脚，低电平点亮）常亮表示测试进行中，
//!   全部断言通过后熄灭；任一断言失败时程序停机，LED 保持点亮；
//! - 未接从机时 LED 连闪 3 次后熄灭并停机；
//! - 用逻辑分析仪在 SCL 上测得的频率应与例程报告的
//!   `baudrate()` 一致（100 kHz 与 400 kHz 两档，README 给了
//!   实测方法）。
//!
//! 覆盖的审阅清单条目：B7（四类 API 覆盖与方向切换产生重复 START）、
//! B8（100 kHz / 400 kHz 两档与 `baudrate()` 比对）、
//! B10（空读）、B13（MEN 关闭后是否多出 STOP 的观测波形）。
//!
//! 板测状态：**未板测**，重复 START 与 STOP 波形待逻辑分析仪实测。

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::delay::Delay;

use embedded_hal::i2c::{I2c, Operation, SevenBitAddress};

use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::hsi2c::{Config, Error, Hsi2c, Hsi2cPeri};
use hc32_ddl_hal::peripherals::{PA10, PA11};
use hc32_ddl_hal::{Config as HalConfig, clock};

/// 从机地址（24C02 的常用地址）。
const SLAVE: SevenBitAddress = 0x50;

/// 标准模式速率。
const BAUD_STANDARD: u32 = 100_000;
/// 快速模式速率。
const BAUD_FAST: u32 = 400_000;

/// 读回的长度。
const READ_LEN: usize = 4;

/// 单独一次事务后的静默时间（供逻辑分析仪抓 STOP 波形）。
const QUIET_MS: u32 = 3_000;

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

    // 探测从机：写一个字节，看有没有人应答。
    {
        let mut i2c = new_hsi2c(BAUD_STANDARD);
        match i2c.write(SLAVE, &[0x00]) {
            Ok(()) => {}
            Err(Error::NoAcknowledge) => {
                // 未接从机：闪 3 次后停机，等复位。
                blink(&mut led, &mut delay, 3);
                loop {
                    delay.delay_ms(500);
                }
            }
            Err(other) => panic!("探测写失败（检查上拉电阻与从机接线）：{other:?}"),
        }
    }

    // 两档速率各跑一遍完整的 API 覆盖。
    check_api_set(BAUD_STANDARD, &mut delay);
    check_api_set(BAUD_FAST, &mut delay);

    // 单独一次事务后长时间静默：观察主机使能关闭（MCR.MEN = 0）
    // 之后总线上是否多出一个 STOP（RM 17.3.3.2：主机被禁用时
    // 发送缓冲区被持续清空，缓冲区空后 I2C 自动生成 STOP 条件）。
    {
        let mut i2c = new_hsi2c(BAUD_STANDARD);
        i2c.write(SLAVE, &[0x00]).expect("观察用写事务失败");
        delay.delay_ms(QUIET_MS);
    }

    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}

/// 新建一个 HSI2C 主机实例（SCL = PA11，SDA = PA10）。
fn new_hsi2c(baudrate: u32) -> Hsi2c<'static> {
    // safety: 单线程例程，上一个实例已析构，同名单例没有第二个持有者。
    Hsi2c::new(
        unsafe { Hsi2cPeri::steal() },
        unsafe { PA11::steal() },
        unsafe { PA10::steal() },
        Config {
            baudrate,
            ..Config::default()
        },
    )
    .expect("HSI2C 应能配置该速率")
}

/// 在指定速率下覆盖四类 API 与空读。
fn check_api_set(baudrate: u32, delay: &mut Delay) {
    let mut i2c = new_hsi2c(baudrate);

    // 实际速率与目标的量化误差（RM 表 17-1：SCL 周期只能取整数倍）。
    let actual = i2c.baudrate();
    let error = (actual as i64 - baudrate as i64).abs() * 10_000 / baudrate as i64;
    assert!(
        error <= 300,
        "SCL 速率量化误差应小于 3%，目标 {baudrate}，实际 {actual}"
    );

    // 1) write：只发地址 + 数据，末尾 STOP。
    i2c.write(SLAVE, &[0x11, 0x22]).expect("write 应成功");

    // 2) read：只发地址 + 读方向，末尾 STOP。连续读两次，两次内容
    //    应一致（从机在两次读之间没有变化）。
    let mut plain = [0u8; READ_LEN];
    i2c.read(SLAVE, &mut plain).expect("read 应成功");
    let mut plain2 = [0u8; READ_LEN];
    i2c.read(SLAVE, &mut plain2).expect("第二次 read 应成功");
    assert_eq!(plain, plain2, "两次普通读的内容应一致");

    // 3) write_read：先写后读，中间是重复 START（RM 17.3.3.1）。
    let mut wr = [0u8; READ_LEN];
    i2c.write_read(SLAVE, &[0x33], &mut wr)
        .expect("write_read 应成功");

    // 4) transaction：显式给出写、读两组操作，方向切换处同样产生
    //    重复 START。
    let mut tx = [0u8; READ_LEN];
    let mut ops = [
        Operation::Write(&[0x33u8][..]),
        Operation::Read(&mut tx[..]),
    ];
    i2c.transaction(SLAVE, &mut ops)
        .expect("transaction 应成功");

    // write_read 与 transaction 都先写同一个字节再重复 START 读，
    // 数据内容应相同。
    assert_eq!(wr, tx, "write_read 与 transaction 的读内容应一致");

    // 5) 空读：长度为 0 的读仍要产生地址阶段与 STOP（RM 17.3.3.2
    //    说明此时不得让发送缓冲区空掉，否则主机把 SCL 持续拉低）。
    i2c.read(SLAVE, &mut []).expect("空读应成功");

    // 收尾稍作停顿，便于观察总线波形。
    delay.delay_ms(10);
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
