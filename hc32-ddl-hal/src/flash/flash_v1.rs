//! FLASH `ddl_v1` 寄存器后端（HC32L021，RM 4 章）。
//!
//! 紧凑型布局：CR/IFR/ICLR/BYPASS/SLOCK0（0x20~0x30）+ LOCK_ST（0x6C，
//! RM 4.4.1 表 4-3），无擦写时序寄存器（时序硬件固定）。SLOCK0 32 位
//! （位 k 保护 Sector 4k~4k+3，共 128 Sector，RM 4.4.6）；容量经 RM
//! 23.3.3 容量寄存器读出（各料号 64 KB，RM 4.1）。报警标志/清除位为
//! IFR/ICLR 的 PC（位 0）与 PROT（位 1），IE 在 CR[6:5]（位 5 = PC
//! 报警、位 6 = 保护报警，RM 4.4.2）。

use super::write_protected;
use crate::pac;

/// FLASH 容量寄存器（RM 23.3.3，基址 0x0010_0760，单位字节，只读；
/// 0x0001_0000 代表 64 KB）。
const FLASH_SIZE_ADDR: *const u32 = 0x0010_0760 as *const u32;

/// 全片解锁/加锁的 SLOCK0 值（RM 4.3.2 步骤 5 为 0xFFFFFFFF；SDK
/// `FLASH_UnlockAllSector`/`FLASH_LockAllSector` 同值）。
const SLOCK_UNLOCK_ALL: u32 = 0xFFFF_FFFF;
const SLOCK_LOCK_ALL: u32 = 0x0000_0000;

/// 读 FLASH 容量（RM 23.3.3）。
pub(super) fn read_capacity() -> u32 {
    // safety: 芯片固定的已映射只读区，无副作用。
    unsafe { FLASH_SIZE_ADDR.read_volatile() }
}

/// 全片解锁 SLOCK0（[`super::Flash::prepare_op`] 用）。
pub(super) fn unlock_all() {
    set_slock(SLOCK_UNLOCK_ALL);
}

/// 全片加锁 SLOCK0（[`super::Flash::finish_op`] 用）。
pub(super) fn lock_all() {
    set_slock(SLOCK_LOCK_ALL);
}

/// 读取 SLOCK0 保护位图（RM 4.4.6）。
pub(super) fn slock_read() -> u32 {
    pac::FLASH.slock0().read().slock()
}

/// 整写 SLOCK0（受保护寄存器，改写需 BYPASS 序列，RM 4.2.3/4.4.6）。
pub(super) fn slock_write(mask: u32) {
    set_slock(mask);
}

/// IFR.PC：擦写 PC 地址报警标志（RM 4.4.3）。
pub(super) fn flag_pc() -> bool {
    pac::FLASH.ifr().read().pc()
}

/// IFR.PROT：擦写保护报警标志（RM 4.4.3）。
pub(super) fn flag_protected() -> bool {
    pac::FLASH.ifr().read().prot()
}

/// 清除 PC 报警标志：ICLR.PC 写 0、PROT 写 1（写 0 清除、写 1 无效，
/// RM 4.4.4；另一位置 1 避免连带清除并发置位的标志）。
pub(super) fn clear_pc() {
    pac::FLASH.iclr().write(|w| {
        w.set_pc(false);
        w.set_prot(true);
    });
}

/// 清除 PROT 报警标志（同 [`clear_pc`] 的反写技巧，RM 4.4.4）。
pub(super) fn clear_protected() {
    pac::FLASH.iclr().write(|w| {
        w.set_pc(true);
        w.set_prot(false);
    });
}

/// 设置全片只读 CR.RO（受保护寄存器，改写需 BYPASS 序列，RM 4.4.2）。
pub(super) fn set_ro(enable: bool) {
    write_protected(
        || pac::FLASH.cr().modify(|w| w.set_ro(enable)),
        || pac::FLASH.cr().read().ro() == enable,
        "FLASH_CR.RO",
    );
}

/// 读取读保护等级 LOCK_ST（只读，RM 4.4.7；等级由编程工具配置）。
pub(super) fn protect_level() -> u8 {
    pac::FLASH.lock_st().read().lock_st()
}

/// 整写 SLOCK0（受保护寄存器，RM 4.2.3/4.4.6）。
fn set_slock(mask: u32) {
    write_protected(
        || pac::FLASH.slock0().write(|w| w.set_slock(mask)),
        || pac::FLASH.slock0().read().slock() == mask,
        "FLASH_SLOCK0",
    );
}
