//! FLASH `ddl_v3` 寄存器后端（HC32L110，RM 7 章）。
//!
//! 时序型布局：TNVS/TPGS/TPROG/TSERASE/TMERASE/TPRCV/TSRCV/TMRCV 八个
//! 擦写时序寄存器（0x00~0x1C）+ CR/IFR/ICLR/BYPASS/SLOCK
//! （0x20~0x30）。SLOCK 16 位（每 2 KB 一个保护位）；容量随料号
//! （16/32 KB），经 0x0010_0C70 容量寄存器读出（RM 26.3）。

use super::write_protected;
use crate::pac;

/// FLASH 容量寄存器（RM 26.3，基址 0x0010_0C70，单位字节，只读）。
const FLASH_SIZE_ADDR: *const u32 = 0x0010_0C70 as *const u32;

/// 全片解锁/加锁的 SLOCK 值（RM 7.8.13；SDK `FLASH_UnlockAllSector`/
/// `FLASH_LockAllSector` 同值）。
const SLOCK_UNLOCK_ALL: u16 = 0xFFFF;
const SLOCK_LOCK_ALL: u16 = 0x0000;

/// 读 FLASH 容量（RM 26.3）。
pub(super) fn read_capacity() -> u32 {
    // safety: 芯片固定的已映射只读区，无副作用。
    unsafe { FLASH_SIZE_ADDR.read_volatile() }
}

/// 全片解锁 SLOCK（[`super::Flash::prepare_op`] 用）。
pub(super) fn unlock_all() {
    set_slock(SLOCK_UNLOCK_ALL);
}

/// 全片加锁 SLOCK（[`super::Flash::finish_op`] 用）。
pub(super) fn lock_all() {
    set_slock(SLOCK_LOCK_ALL);
}

/// 读取 SLOCK 保护位图（RM 7.8.13）。
pub(super) fn slock_read() -> u16 {
    pac::FLASH.slock().read().slock()
}

/// 整写 SLOCK（受保护寄存器，改写需 BYPASS 序列，RM 7.7/7.8.13）。
pub(super) fn slock_write(mask: u16) {
    set_slock(mask);
}

/// IFR.IF0：擦写 PC 地址报警标志（RM 7.8.10）。
pub(super) fn flag_pc() -> bool {
    pac::FLASH.ifr().read().if0()
}

/// IFR.IF1：擦写保护报警标志（RM 7.8.10）。
pub(super) fn flag_protected() -> bool {
    pac::FLASH.ifr().read().if1()
}

/// 清除 IF0 报警标志：ICLR 位 0 写 0、位 1 写 1（写 0 清除、写 1
/// 无效，RM 7.8.11；另一位置 1 避免连带清除并发置位的标志）。
pub(super) fn clear_pc() {
    pac::FLASH.iclr().write(|w| {
        w.set_iclr0(false);
        w.set_iclr1(true);
    });
}

/// 清除 IF1 报警标志（同 [`clear_pc`] 的反写技巧，RM 7.8.11）。
pub(super) fn clear_protected() {
    pac::FLASH.iclr().write(|w| {
        w.set_iclr0(true);
        w.set_iclr1(false);
    });
}

/// 按 RM 7.4 表 7-1 公式装载八个擦写时序寄存器（`hz` 为 HCLK 频率，
/// 已由 [`super::Flash::configure_timing`] 校验在 1~32 MHz）。
///
/// RM 7.4 寄存器公式（4 MHz 示例值）：TNVS=8×HCLK、TPGS=5.75×HCLK、
/// TPROG=6.75×HCLK、TSERASE=4500×HCLK、TMERASE=35000×HCLK、
/// TPRCV=6×HCLK、TSRCV=60×HCLK、TMRCV=250×HCLK（HCLK 单位 MHz）。
/// 5.75/6.75 倍的 4 MHz 基准为整数 23/27，故统一按基准 × hz/4 MHz
/// 计算；32 MHz 时最大值为 TMERASE=1120000，在 21 位字段内。
pub(super) fn configure_timing(hz: u32) {
    let scale = |base_4mhz: u64| (base_4mhz * hz as u64 + 2_000_000) / 4_000_000;
    let tnvs = scale(32);
    let tpgs = scale(23);
    let tprog = scale(27);
    let tserase = scale(4500);
    let tmerase = scale(35000);
    let tprcv = scale(6);
    let tsrcv = scale(60);
    let tmrcv = scale(250);

    write_protected(
        || pac::FLASH.tnvs().write(|w| w.set_tnvs(tnvs as u16)),
        || pac::FLASH.tnvs().read().tnvs() as u64 == tnvs,
        "FLASH_TNVS",
    );
    write_protected(
        || pac::FLASH.tpgs().write(|w| w.set_tpgs(tpgs as u8)),
        || pac::FLASH.tpgs().read().tpgs() as u64 == tpgs,
        "FLASH_TPGS",
    );
    write_protected(
        || pac::FLASH.tprog().write(|w| w.set_tprog(tprog as u8)),
        || pac::FLASH.tprog().read().tprog() as u64 == tprog,
        "FLASH_TPROG",
    );
    write_protected(
        || {
            pac::FLASH
                .tserase()
                .write(|w| w.set_tserase(tserase as u32))
        },
        || pac::FLASH.tserase().read().tserase() as u64 == tserase,
        "FLASH_TSERASE",
    );
    write_protected(
        || {
            pac::FLASH
                .tmerase()
                .write(|w| w.set_tmerase(tmerase as u32))
        },
        || pac::FLASH.tmerase().read().tmerase() as u64 == tmerase,
        "FLASH_TMERASE",
    );
    write_protected(
        || pac::FLASH.tprcv().write(|w| w.set_tprcv(tprcv as u16)),
        || pac::FLASH.tprcv().read().tprcv() as u64 == tprcv,
        "FLASH_TPRCV",
    );
    write_protected(
        || pac::FLASH.tsrcv().write(|w| w.set_tsrcv(tsrcv as u16)),
        || pac::FLASH.tsrcv().read().tsrcv() as u64 == tsrcv,
        "FLASH_TSRCV",
    );
    write_protected(
        || pac::FLASH.tmrcv().write(|w| w.set_tmrcv(tmrcv as u16)),
        || pac::FLASH.tmrcv().read().tmrcv() as u64 == tmrcv,
        "FLASH_TMRCV",
    );
}

/// 整写 SLOCK（受保护寄存器，RM 7.7/7.8.13）。
fn set_slock(mask: u16) {
    write_protected(
        || pac::FLASH.slock().write(|w| w.set_slock(mask)),
        || pac::FLASH.slock().read().slock() == mask,
        "FLASH_SLOCK",
    );
}
