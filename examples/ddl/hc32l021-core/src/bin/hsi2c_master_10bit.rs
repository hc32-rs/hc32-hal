//! HSI2C 主机：10 位地址读写，覆盖「写向地址 + 重复 START + 读向头字节」。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：
//!
//! - PA10（第 15 脚，HSI2C_SDA，DS Rev1.20 表 3-2 的 AF6）→ 从机 SDA；
//! - PA11（第 16 脚，HSI2C_SCL，同表 AF6）→ 从机 SCL；
//! - **SDA 与 SCL 各经一只 4.7 kΩ 上拉电阻接 VCC**（RM 17.3.2）。
//!
//! 从机要求：10 位地址 0x2AA 的 I2C 从机。程序先做一次探测写：
//! 若从机不应答（`Err(NoAcknowledge)`），LED 闪 3 次表示「未接
//! 10 位从机，后续检查跳过」，程序停在此状态等待复位。
//!
//! 预期现象：LED（PA12，第 20 脚，低电平点亮）常亮表示测试进行中，
//! 全部断言通过后熄灭；任一断言失败时程序停机，LED 保持点亮。
//!
//! 线上序列（I2C 标准 NXP UM10204 §3.1.11）：
//!
//! - 写：`START` → 头字节 `0b1111_0_A9_A8_0`（0x2AA → 0xF4）→
//!   地址低字节 0xAA → 数据 → `STOP`；
//! - 读：`START` → 0xF4 → 0xAA → **重复 START** → 读头字节 0xF5
//!   → 数据（末字节由主机 NACK）→ `STOP`。
//!
//! 覆盖的审阅清单条目：B9（10 位地址的两段序列）。
//!
//! 注意：RM 17.5.11 的主机命令字只有 8 位 `DATA` 字段，**手册没有
//! 描述主机的 10 位地址序列**，厂商 SDK 的主机接口也只接受 8 位
//! 地址字节；驱动按 I2C 标准实现（见差异台账），本例程正是用来
//! 上板核对这段序列的。
//!
//! 板测状态：**未板测**，10 位地址序列待上板用逻辑分析仪实测。

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::delay::Delay;

use embedded_hal::i2c::{I2c, Operation, TenBitAddress};

use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::hsi2c::{Config, Error, Hsi2c, Hsi2cPeri};
use hc32_ddl_hal::peripherals::{PA10, PA11};
use hc32_ddl_hal::{Config as HalConfig, clock};

/// 10 位从机地址。
const SLAVE: TenBitAddress = 0x2AA;

/// 速率。
const BAUDRATE: u32 = 100_000;

/// 读回的长度。
const READ_LEN: usize = 4;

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

    // 探测 10 位从机。
    {
        let mut i2c = new_hsi2c();
        match i2c.write(SLAVE, &[0x00]) {
            Ok(()) => {}
            Err(Error::NoAcknowledge) => {
                blink(&mut led, &mut delay, 3);
                loop {
                    delay.delay_ms(500);
                }
            }
            Err(other) => panic!("探测写失败（检查上拉电阻与从机接线）：{other:?}"),
        }
    }

    let mut i2c = new_hsi2c();

    // 1) 写：START + 0xF4 + 0xAA + 数据 + STOP。
    i2c.write(SLAVE, &[0x11, 0x22]).expect("10 位写应成功");

    // 2) 读：START + 0xF4 + 0xAA + 重复 START + 0xF5 + 数据 + STOP。
    //    连续读两次，两次内容应一致。
    let mut plain = [0u8; READ_LEN];
    i2c.read(SLAVE, &mut plain).expect("10 位读应成功");
    let mut plain2 = [0u8; READ_LEN];
    i2c.read(SLAVE, &mut plain2).expect("第二次 10 位读应成功");
    assert_eq!(plain, plain2, "两次普通读的内容应一致");

    // 3) write_read：先写后读，中间是重复 START。
    let mut wr = [0u8; READ_LEN];
    i2c.write_read(SLAVE, &[0x33], &mut wr)
        .expect("10 位 write_read 应成功");

    // 4) transaction：显式给出写、读两组操作。10 位读的起始会先发
    //    一段写方向的地址（0xF4 + 0xAA），再用重复 START 重发读头
    //    字节 0xF5。
    let mut tx = [0u8; READ_LEN];
    let mut ops = [
        Operation::Write(&[0x33u8][..]),
        Operation::Read(&mut tx[..]),
    ];
    i2c.transaction(SLAVE, &mut ops)
        .expect("10 位 transaction 应成功");

    // write_read 与 transaction 的读部分应一致。
    assert_eq!(wr, tx, "write_read 与 transaction 的读内容应一致");

    // 5) 空读：长度为 0 的读仍要产生地址阶段与 STOP。
    i2c.read(SLAVE, &mut []).expect("10 位空读应成功");

    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}

/// 新建一个 HSI2C 主机实例（SCL = PA11，SDA = PA10）。
fn new_hsi2c() -> Hsi2c<'static> {
    // safety: 单线程例程，上一个实例已析构，同名单例没有第二个持有者。
    Hsi2c::new(
        unsafe { Hsi2cPeri::steal() },
        unsafe { PA11::steal() },
        unsafe { PA10::steal() },
        Config {
            baudrate: BAUDRATE,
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
