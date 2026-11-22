//! 高级加密标准模块（AES，HC32L13x，AES `ddl_v1`，基址 0x4002_1400，
//! RM 25 章）。
//!
//! 硬件 AES-128 分组加解密，执行结果符合 FIPS PUB 197，**仅支持 128 位
//! 密钥**（RM 25.1.1/25.1.2）。寄存器布局（RM 25.2）：
//!
//! - `AES_CR`（偏移 0x00，镜像地址 0x30）：位 0 `START` 写 1 启动运算，
//!   运算结束后硬件自动清 0，软件查询其为 0 即完成（RM 25.2.1 说明 1）；
//!   位 1 `MODE`（0 = 加密，1 = 解密）。寄存器与数据寄存器仅在
//!   START = 0 时可写，运算中写入被忽略、读数据寄存器得全 0
//!   （RM 25.2.1 说明 2、25.2.2 说明 2/3）。
//! - `AES_Data0..3`（偏移 0x10~0x1C）：128 位明文/密文，四个 32 位
//!   寄存器按小端拼接（RM 25.2.2 示例：数据
//!   0xFFEEDDCCBBAA99887766554433221100 依次填 Data0..3 =
//!   0x33221100、0x77665544、0xBBAA9988、0xFFEEDDCC）。
//! - `AES_Key0..3`（偏移 0x20~0x2C）：128 位密钥，同样按小端拼接
//!   （RM 25.2.3）。
//!
//! 仅支持 32 位访问，其它位宽触发硬件异常；偏移 ≥ 0x40 的访问同样触发
//! 异常（RM 25.3）——本驱动只使用上述寄存器、按字访问。一次运算的耗时
//! 为加密 216 周期、解密 286 周期（RM 25.5 表 25-3），本驱动以轮询
//! START 等待完成。
//!
//! RM 25.4.4 数据示例（板测已知答案向量）：
//!
//! ```text
//! 明文（字节序）  00 11 22 33 44 55 66 77 88 99 AA BB CC DD EE FF
//! 密钥（字节序）  00 01 02 03 04 05 06 07 08 09 0A 0B 0C 0D 0E 0F
//! 密文（字节序）  69 C4 E0 D8 6A 7B 04 30 D8 CD B7 80 70 B4 C5 5A
//! ```

use crate::clock::{PeripheralGate, enable_peripheral};
use crate::pac;
use crate::peripheral::Peri;

/// AES 实例单例（HC32L13x）。
#[derive(Copy, Clone)]
pub struct AesPeri {
    _private: (),
}

impl AesPeri {
    /// 直接取得该实例，绕过 [`crate::init`] 的独占检查。
    ///
    /// # Safety
    ///
    /// 调用方须保证同一实例不被两处同时持有。
    pub const unsafe fn steal() -> Peri<'static, Self> {
        unsafe { Peri::new_unchecked(Self { _private: () }) }
    }
}

impl crate::peripheral::PeripheralType for AesPeri {}

/// AES-128 分组加解密驱动。
///
/// 经 [`Aes::new`] 取得；门控（PERI_CLKEN.AES，RM 3.5.9 位 27）在构造时
/// 开启。PERI_RESET 位 27（RM 4.2.2，R/W）复位默认为 1（正常工作），
/// 本驱动不操作该位；若他处将其清 0，模块将处于复位状态，须重新置 1
/// 方可使用。
pub struct Aes<'d> {
    /// 持有实例单例维持独占；寄存器访问经 PAC 全局常量。
    #[allow(dead_code)]
    peri: Peri<'d, AesPeri>,
}

impl<'d> Aes<'d> {
    /// 接管 AES 实例并开启其门控。
    pub fn new(peri: Peri<'d, AesPeri>) -> Self {
        enable_peripheral(PeripheralGate::Aes, true);
        Self { peri }
    }

    /// AES-128 加密一个分组（RM 25.4.2）。
    ///
    /// `key` 与 `plaintext` 为四个小端拼接的 32 位字（`key[0]` 为
    /// 密钥最低字，即 RM 25.2.3 的 Key0）。返回密文的四个字。
    pub fn encrypt(&mut self, key: &[u32; 4], plaintext: &[u32; 4]) -> [u32; 4] {
        self.crypt(key, plaintext, false)
    }

    /// AES-128 解密一个分组（RM 25.4.3）。返回明文的四个字。
    pub fn decrypt(&mut self, key: &[u32; 4], ciphertext: &[u32; 4]) -> [u32; 4] {
        self.crypt(key, ciphertext, true)
    }

    /// [`Aes::encrypt`] 的字节便捷封装（16 字节小端分组）。
    pub fn encrypt_bytes(&mut self, key: &[u8; 16], plaintext: &[u8; 16]) -> [u8; 16] {
        let words = self.crypt(&words(key), &words(plaintext), false);
        bytes(words)
    }

    /// [`Aes::decrypt`] 的字节便捷封装（16 字节小端分组）。
    pub fn decrypt_bytes(&mut self, key: &[u8; 16], ciphertext: &[u8; 16]) -> [u8; 16] {
        let words = self.crypt(&words(key), &words(ciphertext), true);
        bytes(words)
    }

    /// 写密钥与数据，置 MODE/START 启动运算，轮询 START 归零后读回结果
    /// （RM 25.4.2/25.4.3）。
    fn crypt(&mut self, key: &[u32; 4], data: &[u32; 4], decrypt: bool) -> [u32; 4] {
        let r = pac::AES;
        r.key0().write(|w| w.set_key0(key[0]));
        r.key1().write(|w| w.set_key0(key[1]));
        r.key2().write(|w| w.set_key0(key[2]));
        r.key3().write(|w| w.set_key0(key[3]));
        r.data0().write(|w| w.set_data0(data[0]));
        r.data1().write(|w| w.set_data0(data[1]));
        r.data2().write(|w| w.set_data0(data[2]));
        r.data3().write(|w| w.set_data0(data[3]));
        // RM 25.4.2 Step3/Step4 可同时：MODE 与 START 一次写入。
        r.cr().write(|w| {
            w.set_mode(decrypt);
            w.set_start(true);
        });
        // safety: 硬件保证运算结束后清 START（RM 25.2.1 说明 1），
        // 最长 286 周期（RM 25.5），无超时路径。
        while r.cr().read().start() {}
        [
            r.data0().read().data0(),
            r.data1().read().data0(),
            r.data2().read().data0(),
            r.data3().read().data0(),
        ]
    }
}

/// 16 字节小端分组 ↔ 四个 32 位字（RM 25.2.2/25.2.3 拼接顺序）。
fn words(block: &[u8; 16]) -> [u32; 4] {
    let mut out = [0u32; 4];
    let mut i = 0;
    while i < 4 {
        out[i] = u32::from_le_bytes([
            block[i * 4],
            block[i * 4 + 1],
            block[i * 4 + 2],
            block[i * 4 + 3],
        ]);
        i += 1;
    }
    out
}

fn bytes(words: [u32; 4]) -> [u8; 16] {
    let mut out = [0u8; 16];
    let mut i = 0;
    while i < 4 {
        out[i * 4..i * 4 + 4].copy_from_slice(&words[i].to_le_bytes());
        i += 1;
    }
    out
}
