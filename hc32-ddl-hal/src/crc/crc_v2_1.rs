//! HC32L13x CRC 寄存器操作（`crc/ddl_v2_1`，基址 0x4002_0900，RM 23 章）。
//!
//! 寄存器列表（RM 23.5.1）：
//!
//! - `CRC_CR`（偏移 0x00，复位值 0x1）：位 0 `CR` 选择编码方式
//!   （0 = CRC-16，1 = CRC-32，RW）；位 1 `FLAG` 为校验结果（RO，
//!   0 = 校验错误，1 = 校验正确）。
//! - `CRC_RESULT`（偏移 0x04，RW 32 位）：读出计算结果（CRC-16 读
//!   位 15:0）；写入初值初始化计算（CRC-16 写 0xFFFF，CRC-32 写
//!   0xFFFF_FFFF，RM 23.5.3）。
//! - `CRC_DATA`（偏移 0x80，只写）：待运算数据入口，支持 8/16/32 位
//!   写入（共用实现见模块入口）。
//!
//! 两种编码方式共享同一数据通路，经 CR.CR 切换（RM 23.3.2）；编码/
//! 校验模式的步序见 RM 23.4.1~23.4.4。与 L110 `crc_ddl_v1` 的差异：
//! 本版本有独立的控制寄存器（v1 的 FLAG 在 RESULT 位 16、无方式选
//! 择），CRC-32 多项式与初值见 RM 23.2/23.4.3。

use super::Algorithm;
use crate::pac;

/// 选择编码方式并初始化：写 CR.CR，再向 RESULT 写初值（RM 23.4.1~4
/// Step1/Step2）。
pub fn init(algorithm: Algorithm) {
    pac::CRC.cr().modify(|w| w.set_cr(algorithm.encode()));
    pac::CRC
        .result()
        .write(|w| w.set_result(algorithm.init_value()));
}

/// 读 RESULT.RESULT（RM 23.5.3）。
pub fn result() -> u32 {
    pac::CRC.result().read().result()
}

/// 按算法位宽追加待校验的 CRC 值（低字节/低半字在前，先低后高）。
///
/// 追加写入的宽度与数据写入位宽无关（SDK `CRCx_Check8/16/32` 一致）：
/// CRC-16 追加 2 字节（一次 16 位写），CRC-32 追加 4 字节（一次 32 位
/// 写）。写 CRC_DATA @0x80。
pub fn append_crc(algorithm: Algorithm, crc: u32) {
    // safety: 地址为 CRC_DATA 寄存器，基址 4 对齐；调用方持有单例，无
    // 并发访问。
    unsafe {
        match algorithm {
            Algorithm::Crc16 => {
                (pac::CRC.data().as_ptr() as *mut u16).write_volatile(crc as u16);
            }
            Algorithm::Crc32 => {
                (pac::CRC.data().as_ptr() as *mut u32).write_volatile(crc);
            }
        }
    }
}

/// 读 CR.FLAG（RM 23.5.2 位 1）。
pub fn flag() -> bool {
    pac::CRC.cr().read().flag()
}
