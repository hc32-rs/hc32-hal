//! HC32L110 CRC 寄存器操作（`crc/ddl_v1`，RM 20 章）。
//!
//! 本外设只有两个寄存器（RM 20.5.1）：
//!
//! - `CRC_RESULT`（偏移 0x04）：位 15:0 `RESULT` 为 CRC 结果（读出计算值，
//!   写入 0xFFFF 初始化计算）；位 16 `FLAG` 为校验结果（只读）。
//! - `CRC_DATA`（偏移 0x80）：待运算数据入口，只写，单次写入可选 8/16/32
//!   位（共用实现见模块入口）。
//!
//! 算法固定为 CRC-16，生成多项式 x¹⁶+x¹²+x⁵+1（即 0x1021），执行标准
//! ISO/IEC 13239（RM 20.2/20.3.2，DS CRC 小节同）；初值 0xFFFF 取自
//! RM 20.4.1 编码示例第一步。输入/输出是否反转、有无异或输出 RM 与 DS
//! 均未说明（手册未说明）：按「不反转」解读即为软件定义 CRC-16/
//! CCITT-FALSE，对 `"123456789"` 应得 0x29B1——该等价性属手册外推断，
//! 列为板测首验项，由 STK 例程验证。

use crate::pac;

/// 初始化：向 RESULT 写 0xFFFF（RM 20.4.1/20.4.2 Step1）。
pub fn init() {
    pac::CRC.result().write(|w| w.set_result(0xFFFF));
}

/// 读 RESULT.RESULT（RM 20.5.2 位 15:0）。
pub fn result() -> u16 {
    pac::CRC.result().read().result()
}

/// 追加待校验的 CRC 值（一次 16 位写，CRC_DATA @0x80，位序说明见模块
/// 入口 FLAG 一节）。
pub fn append_crc16(crc: u16) {
    // safety: 地址为 CRC_DATA 寄存器，半字对齐；调用方持有单例，无
    // 并发访问。
    let ptr = pac::CRC.data().as_ptr() as *mut u16;
    unsafe { ptr.write_volatile(crc) };
}

/// 读 RESULT.FLAG（RM 20.5.2 位 16）。
pub fn flag() -> bool {
    pac::CRC.result().read().flag()
}
