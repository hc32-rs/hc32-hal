//! AES 自检：按 RM 25.4.4 已知答案向量验证 AES-128 加密/解密。
//!
//! 例程所需接线（HC32L136K8TA，HC32L13X_STK）：板载 LED 接 PD05，高电平
//! 点亮（输出 1 亮、输出 0 灭）。无需其他接线。
//!
//! 预期现象：
//! - 全部通过：LED 常亮；
//! - 任一失败：LED 按"短闪 N 次（120 ms）+ 熄灭 900 ms"循环指示失败项：
//!   N=1 字接口加密结果与 RM 25.4.4 已知答案不符；
//!   N=2 字接口解密结果与 RM 25.4.4 已知答案不符；
//!   N=3 字节接口加解密往返不符。
//!
//! 已知答案向量（RM 25.4.4 / 表 25-2，即 FIPS-197 附录 B 向量）：
//!
//! ```text
//! 明文（字节序）  00 11 22 33 44 55 66 77 88 99 AA BB CC DD EE FF
//! 密钥（字节序）  00 01 02 03 04 05 06 07 08 09 0A 0B 0C 0D 0E 0F
//! 密文（字节序）  69 C4 E0 D8 6A 7B 04 30 D8 CD B7 80 70 B4 C5 5A
//! ```

#![no_std]
#![no_main]

use cortex_m::{Peripherals, delay::Delay};
use cortex_m_rt::entry;
use panic_halt as _;

use hc32_ddl_hal::aes::Aes;
use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::{Config, clock};

/// RM 25.4.4 明文/密钥/密文（字节序）。
const PLAINTEXT: [u8; 16] = [
    0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE,
    0xFF,
];
const KEY: [u8; 16] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E,
    0x0F,
];
const CIPHERTEXT: [u8; 16] = [
    0x69, 0xC4, 0xE0, 0xD8, 0x6A, 0x7B, 0x04, 0x30, 0xD8, 0xCD, 0xB7, 0x80, 0x70, 0xB4, 0xC5,
    0x5A,
];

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
    let mut aes = Aes::new(p.AES);

    // 字接口：RM 25.2.2/25.2.3 的小端字拼接（Data0 = 0x33221100 等）。
    let plaintext_words = [
        0x3322_1100,
        0x7766_5544,
        0xBBAA_9988,
        0xFFEE_DDCC,
    ];
    let key_words = [0x0302_0100, 0x0706_0504, 0x0B0A_0908, 0x0F0E_0D0C];
    let ciphertext_words = [
        0xD8E0_C469,
        0x3004_7B6A,
        0x80B7_CDD8,
        0x5AC5_B470,
    ];

    let cipher = aes.encrypt(&key_words, &plaintext_words);
    if cipher != ciphertext_words {
        fail(&mut led, &mut delay, 1);
    }
    let plain = aes.decrypt(&key_words, &ciphertext_words);
    if plain != plaintext_words {
        fail(&mut led, &mut delay, 2);
    }

    // 字节接口：与 RM 25.4.4 已知答案比对并验证往返。
    let cipher = aes.encrypt_bytes(&KEY, &PLAINTEXT);
    if cipher != CIPHERTEXT {
        fail(&mut led, &mut delay, 3);
    }
    let plain = aes.decrypt_bytes(&KEY, &cipher);
    if plain != PLAINTEXT {
        fail(&mut led, &mut delay, 3);
    }

    // 全部通过：常亮（高电平点亮）。
    led.set_high();
    loop {
        delay.delay_ms(1000);
    }
}
