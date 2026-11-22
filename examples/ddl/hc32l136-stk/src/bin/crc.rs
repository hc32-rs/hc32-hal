//! CRC 自检：按 RM 第 23 章验证 CRC-16/CRC-32 编码/校验模式、写入位宽
//! 与 FLAG 行为（对照 SDK 例程 `example/crc/crc_crc16`、`crc_crc32`）。
//!
//! 例程所需接线（HC32L136K8TA，HC32L13X_STK）：板载 LED 接 PD05，高电平
//! 点亮（输出 1 亮、输出 0 灭）。无需其他接线。
//!
//! 预期现象：
//! - 全部通过：LED 常亮；
//! - 任一失败：LED 按"短闪 N 次（120 ms）+ 熄灭 900 ms"循环指示失败项：
//!   N=1 CRC-16 编码结果与软件参考不符；
//!   N=2 CRC-32 编码结果与软件参考不符；
//!   N=3 正确值校验 FLAG 不为 1；
//!   N=4 篡改数据后 FLAG 不为 0；
//!   N=5 三种写入位宽结果不一致；
//!   N=6 空序列 init 后 RESULT 未回到初值。
//!
//! 软件参考实现按 RM 23.2 多项式与 RM 23.4.1/23.4.3 初值逐位计算，每
//! 字节 MSB 在前、无输入输出反转、无异或输出（驱动模块文档的"不反转"
//! 解读）：CRC-16（0x1021，初值 0xFFFF）对 `"123456789"` 得 0x29B1，
//! CRC-32（0x04C1_1DB7，初值 0xFFFF_FFFF）得 0x0376_E6E7。该解读是否与
//! 硬件位序一致正是板测首验内容（RM 未说明输入输出是否反转）。
//!
//! N=3/N=4 每次校验后读回的 RESULT（追加校验值后的残差）经 `black_box`
//! 保留，可用调试器观察：残差为 0 提示"数据+校验值"把引擎推回零残差；
//! 残差非 0 且 FLAG=1 提示 FLAG 按"与末次写入值比较"判定。判读依据见
//! 驱动模块文档 FLAG 一节。

#![no_std]
#![no_main]

use core::hint::black_box;

use cortex_m::{Peripherals, delay::Delay};
use cortex_m_rt::entry;
use panic_halt as _;

use hc32_ddl_hal::crc::{Algorithm, Crc};
use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::{Config, clock};

/// 编码/校验用报文：软件参考下 CRC-16 = 0x29B1（CCITT-FALSE），
/// CRC-32 = 0x0376_E6E7（不反转解读）。
const MESSAGE: &[u8] = b"123456789";

/// 篡改报文：末字节 0x39（'9'）改为 0x30（'0'）。
const TAMPERED: &[u8] = b"123456780";

/// RM 23.3.3 示例序列的三种位宽喂法（按小端序列化对应同一字节序列）。
const T5_BYTES: &[u8] = &[0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77];
const T5_HALFWORDS: &[u16] = &[0x1100, 0x3322, 0x5544, 0x7766];
const T5_WORDS: &[u32] = &[0x3322_1100, 0x7766_5544];

/// 软件参考 CRC-16：RM 23.2 多项式 0x1021，初值 0xFFFF，每字节 MSB
/// 在前（"不反转"解读）。
fn soft_crc16(data: &[u8]) -> u16 {
    let mut reg: u16 = 0xFFFF;
    for &byte in data {
        reg ^= u16::from(byte) << 8;
        for _ in 0..8 {
            reg = if reg & 0x8000 != 0 {
                (reg << 1) ^ 0x1021
            } else {
                reg << 1
            };
        }
    }
    reg
}

/// 软件参考 CRC-32：RM 23.2 多项式 0x04C1_1DB7，初值 0xFFFF_FFFF，每
/// 字节 MSB 在前、无异或输出（"不反转"解读）。
fn soft_crc32(data: &[u8]) -> u32 {
    let mut reg: u32 = 0xFFFF_FFFF;
    for &byte in data {
        reg ^= u32::from(byte) << 24;
        for _ in 0..8 {
            reg = if reg & 0x8000_0000 != 0 {
                (reg << 1) ^ 0x04C1_1DB7
            } else {
                reg << 1
            };
        }
    }
    reg
}

/// 失败指示：短闪 `n` 次后熄灭 900 ms，循环（LED 高电平点亮）。
fn fail(led: &mut Output, delay: &mut Delay, n: u32) -> ! {
    loop {
        for _ in 0..n {
            led.set_high();
            delay.delay_ms(120);
            led.set_low();
            delay.delay_ms(120);
        }
        delay.delay_ms(900);
    }
}

#[entry]
fn main() -> ! {
    // 保持复位默认时钟：RCH 4 MHz，HCLK = PCLK = 4 MHz。
    let p = hc32_ddl_hal::init(Config::default());

    let mut delay = Delay::new(Peripherals::take().unwrap().SYST, clock::clocks().hclk.0);
    let mut led = Output::new(p.PD05, Level::Low, Drive::High);
    let mut crc = Crc::new(p.CRC);

    // 编码模式：两种算法与软件参考比对（RM 23.4.1/23.4.3）。
    let crc16 = crc.compute_bytes(Algorithm::Crc16, MESSAGE);
    if crc16 != u32::from(soft_crc16(MESSAGE)) {
        fail(&mut led, &mut delay, 1);
    }
    let crc32 = crc.compute_bytes(Algorithm::Crc32, MESSAGE);
    if crc32 != soft_crc32(MESSAGE) {
        fail(&mut led, &mut delay, 2);
    }

    // 校验模式：正确值期待 FLAG=1（RM 23.4.2/23.4.4）。
    if !crc.check_bytes(Algorithm::Crc16, MESSAGE, crc16) {
        black_box(crc.result());
        fail(&mut led, &mut delay, 3);
    }
    if !crc.check_bytes(Algorithm::Crc32, MESSAGE, crc32) {
        black_box(crc.result());
        fail(&mut led, &mut delay, 3);
    }

    // 篡改数据期待 FLAG=0。
    if crc.check_bytes(Algorithm::Crc16, TAMPERED, crc16) {
        black_box(crc.result());
        fail(&mut led, &mut delay, 4);
    }
    if crc.check_bytes(Algorithm::Crc32, TAMPERED, crc32) {
        black_box(crc.result());
        fail(&mut led, &mut delay, 4);
    }

    // 写入位宽一致（RM 23.3.3 示例序列）：编码与校验两种模式、三种
    // 位宽、两种算法。
    let ref16 = u32::from(soft_crc16(T5_BYTES));
    let ref32 = soft_crc32(T5_BYTES);
    let width_ok = crc.compute_bytes(Algorithm::Crc16, T5_BYTES) == ref16
        && crc.compute_u16(Algorithm::Crc16, T5_HALFWORDS) == ref16
        && crc.compute_u32(Algorithm::Crc16, T5_WORDS) == ref16
        && crc.compute_bytes(Algorithm::Crc32, T5_BYTES) == ref32
        && crc.compute_u16(Algorithm::Crc32, T5_HALFWORDS) == ref32
        && crc.compute_u32(Algorithm::Crc32, T5_WORDS) == ref32
        && crc.check_bytes(Algorithm::Crc16, T5_BYTES, ref16)
        && crc.check_u16(Algorithm::Crc16, T5_HALFWORDS, ref16)
        && crc.check_u32(Algorithm::Crc16, T5_WORDS, ref16)
        && crc.check_bytes(Algorithm::Crc32, T5_BYTES, ref32)
        && crc.check_u16(Algorithm::Crc32, T5_HALFWORDS, ref32)
        && crc.check_u32(Algorithm::Crc32, T5_WORDS, ref32);
    if !width_ok {
        fail(&mut led, &mut delay, 5);
    }

    // 空序列：init 后 RESULT 应回初值（RM 23.4.1/23.4.3 Step2）。
    if crc.compute_bytes(Algorithm::Crc16, &[]) != 0xFFFF {
        fail(&mut led, &mut delay, 6);
    }
    if crc.compute_bytes(Algorithm::Crc32, &[]) != 0xFFFF_FFFF {
        fail(&mut led, &mut delay, 6);
    }

    // 全部通过：常亮（高电平点亮）。
    led.set_high();
    loop {
        delay.delay_ms(1000);
    }
}
