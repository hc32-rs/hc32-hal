//! FLASH 控制器（HC32L110，FLASH `ddl_v3`，基址 0x4002_0000，RM 7 章）。
//!
//! 片内 FLASH 映射在 0x0000_0000 起，按 Sector 擦除：每 Sector 512 字节
//! （[`SECTOR_SIZE`]），容量随料号不同（16/32 KB），复位后默认装载 HCLK
//! 4 MHz 对应的擦写时序参数（RM 7.4）。
//!
//! ## 擦写时序与时钟频率
//!
//! 擦写时序参数（FLASH_TNVS/TPGS/TPROG/TSERASE/TMERASE/TPRCV/TSRCV/
//! TMRCV）以 HCLK 频率缩放（RM 7.4 表 7-1）：HCLK 不为 4 MHz 时必须先调用
//! [`Flash::configure_timing`]（参数取 [`crate::clock::clocks`] 的 `hclk`），
//! 否则擦写可能失败。FLASH 操作要求 HCLK 在 1~32 MHz（RM 7.4）。
//! HCLK 超过 24 MHz 时的读等待周期（FLASH_CR.WAIT）由 clock 模块在时钟
//! 切换时配置（RM 7.5），本驱动不操作该位。
//!
//! ## 编程与擦除语义（RM 7.3）
//!
//! - 编程只能将位由 1 写成 0，写入前目标地址必须已被擦除为 0xFF
//!   （[`Flash::write_u8`]/`write_u16`/`write_u32` 不检查该前提）。
//! - 读操作任何时刻可用，数据小端存放（RM 7.3.4）；本驱动的读经
//!   [`embedded_storage::nor_flash::ReadNorFlash`] 切片复制完成。
//! - 从 FLASH 内执行时，擦写期间 CPU 停止取指、硬件自动等待 BUSY 清零；
//!   从 RAM 执行时须软件轮询 BUSY（RM 7.3.1/7.3.2/7.3.3）。本驱动统一
//!   轮询 [`wait_busy`]，两种执行位置都安全。
//! - 对齐要求（RM 7.3）：半字写地址须 2 对齐、字写地址须 4 对齐，否则
//!   系统进入 Hard Fault；驱动在违例前返回 [`Error::Misaligned`]。
//!
//! ## 保护（RM 7.6/7.7）
//!
//! SLOCK 的 16 个位各保护 4 个 Sector（每 2 KB 一个保护位），复位值 0
//! 即全片受保护。每个擦写操作前驱动全片解锁、操作完成后恢复全片加锁
//! （与 SDK `flash.c` 行为一致）；需要持久保护策略时用
//! [`Flash::protection`]/[`Flash::set_protection`]。
//!
//! FLASH_TNVS~TMRCV、FLASH_CR、FLASH_SLOCK 为受保护寄存器：改写前须向
//! FLASH_BYPASS 依次写入 0x5A5A、0xA5A5，两次写入之间不可插入其他写、
//! 不可被中断打断，且每次序列只允许改写一个寄存器（RM 7.7/7.8.12）。
//! 本驱动在 PRIMASK 临界区内完成序列与目标写，并按 RM 7.7 Step4 回读
//! 校验、不一致重试。
//!
//! ## 报警中断（RM 7.6/7.8.9/7.8.10/7.8.11）
//!
//! 擦写被 SLOCK 保护拒绝、或 PC 落在待擦写 Sector 内时，操作无效并置
//! 报警标志 IF1/IF0。中断使能位 IE 与标志一一对应（IE 位 0 ↔ IF0 ↔
//! PC 地址报警，IE 位 1 ↔ IF1 ↔ 保护报警，RM 7.8.9 位 5/6 的字段序）。
//! 中断向量名 `FLASH_RAM`（PAC [`crate::pac::Interrupt::FLASH_RAM`]，
//! IRQ 30；SDK 称 `EfRam_IRQHandler`）。
//!
//! SDK `flash.c` 的中断 API 把两个标志/使能位的对应关系写反（`flash_int0`
//! 注释为保护报警却读写 IF0/IE 位 0），且 `Flash_DisableIrq` 的掩码与
//! 自家 `Flash_EnableIrq` 互相颠倒；本驱动按 RM 字段定义实现，差异已登记
//! `docs/sdk-doc-discrepancies/hc32l110.md`。

use crate::Hertz;
use crate::clock::{PeripheralGate, enable_peripheral};
use crate::pac;
use embedded_storage::nor_flash::{
    ErrorType, NorFlash, NorFlashError, NorFlashErrorKind, ReadNorFlash,
};

/// Sector 容量（字节，RM 7.1：64 个 Sector × 512 字节）。
pub const SECTOR_SIZE: usize = 512;

/// BYPASS 解锁序列键值（RM 7.7）。
const BYPASS_KEY0: u16 = 0x5A5A;
const BYPASS_KEY1: u16 = 0xA5A5;

/// FLASH_CR.OP 操作编码（RM 7.8.9）。
const OP_PROGRAM: u8 = 1;
const OP_SECTOR_ERASE: u8 = 2;
const OP_CHIP_ERASE: u8 = 3;

/// 全片解锁/加锁的 SLOCK 值（RM 7.8.13；SDK `UnlockAll`/`LockAll`）。
const SLOCK_UNLOCK_ALL: u16 = 0xFFFF;
const SLOCK_LOCK_ALL: u16 = 0x0000;

/// FLASH 容量寄存器（RM 26.3，基址 0x0010_0C70，单位字节，只读）。
const FLASH_SIZE_ADDR: *const u32 = 0x0010_0C70 as *const u32;

/// FLASH 驱动错误。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Error {
    /// 地址超出片内 FLASH 容量（容量随料号不同，见 [`Flash::capacity`]）。
    AddressOutOfRange,
    /// 地址未按访问位宽对齐（RM 7.3：半字 2 对齐、字 4 对齐）。
    Misaligned,
    /// HCLK 不在 FLASH 擦写要求的 1~32 MHz 内（RM 7.4）。
    HclkOutOfRange,
}

impl NorFlashError for Error {
    fn kind(&self) -> NorFlashErrorKind {
        match self {
            Error::AddressOutOfRange | Error::Misaligned => NorFlashErrorKind::OutOfBounds,
            Error::HclkOutOfRange => NorFlashErrorKind::Other,
        }
    }
}

/// FLASH 报警标志（RM 7.8.10）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum IntFlag {
    /// IF0：擦写 PC 地址报警——PC 落在待擦写 Sector 地址范围内，操作
    /// 无效（RM 7.6.2）。
    PcAddress,
    /// IF1：擦写保护报警——目标 Sector 被 SLOCK 保护或全片擦除时存在
    /// 受保护 Sector，操作无效（RM 7.6.1）。
    Protected,
}

/// FLASH 控制器驱动。
///
/// 单例外设，经 [`Flash::steal`] 取得；门控（PERI_CLKEN.Flash，RM 3.5.8
/// 位 31）在构造时开启。复位后该门控默认为开，且从 FLASH 取指不受其
/// 影响（RM 3.5.8 注），开启只为显式对齐其余驱动的行为。
pub struct Flash {
    capacity: u32,
}

impl Flash {
    /// 取得 FLASH 驱动并开启其门控，同时读 FLASH 容量寄存器缓存容量
    /// （RM 26.3）。
    ///
    /// # Safety
    ///
    /// 单例外设，调用方须保证全程序只有一份实例在用。
    pub unsafe fn steal() -> Self {
        enable_peripheral(PeripheralGate::Flash, true);
        // safety: 芯片固定的已映射只读区，无副作用。
        let capacity = unsafe { FLASH_SIZE_ADDR.read_volatile() };
        Self { capacity }
    }

    /// 片内 FLASH 容量（字节，来自 RM 26.3 容量寄存器）。
    ///
    /// HC32L110 各料号为 16 KB（B4/C4）或 32 KB（B6/C6）。
    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    /// 按 HCLK 频率装载擦写时序参数（RM 7.4 表 7-1）。
    ///
    /// 八个 FLASH_Tx 参数按 4 MHz 基准值 × HCLK/4 MHz 线性缩放（非整数
    /// 频率四舍五入），精确复现 RM 7.4 表 7-1 的全部频率点。SDK
    /// `Flash_Init` 的频档表是按区间左移的近似（16~32 MHz 档统一 8×
    /// 基准，如 24 MHz 档 TNVS=0x100），与表 7-1 的 24 MHz 列（TNVS=
    /// 0xC0）不一致——本驱动以 RM 表 7-1 逐点值为准（差异已登记
    /// `docs/sdk-doc-discrepancies/hc32l110.md`）。HCLK 超出 1~32 MHz
    /// 返回 [`Error::HclkOutOfRange`]。
    ///
    /// 用 [`crate::clock::init`] 切换过时钟后，应以新频率重新调用本函数；
    /// 不配置时钟（复位默认 4 MHz）时复位值即为正确参数，无需调用。
    pub fn configure_timing(&mut self, hclk: Hertz) -> Result<(), Error> {
        const MIN_HZ: u32 = 1_000_000;
        const MAX_HZ: u32 = 32_000_000;
        let hz = hclk.0;
        if !(MIN_HZ..=MAX_HZ).contains(&hz) {
            return Err(Error::HclkOutOfRange);
        }
        // RM 7.4 寄存器公式（4 MHz 示例值）：TNVS=8×HCLK、TPGS=5.75×HCLK、
        // TPROG=6.75×HCLK、TSERASE=4500×HCLK、TMERASE=35000×HCLK、
        // TPRCV=6×HCLK、TSRCV=60×HCLK、TMRCV=250×HCLK（HCLK 单位 MHz）。
        // 5.75/6.75 倍的 4 MHz 基准为整数 23/27，故统一按基准 × hz/4 MHz
        // 计算；32 MHz 时最大值为 TMERASE=1120000，在 21 位字段内。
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
        Ok(())
    }

    // -----------------------------------------------------------------------
    // 擦写保护（RM 7.6/7.8.13）
    // -----------------------------------------------------------------------

    /// 读取 SLOCK 保护位图：位 k 保护 Sector 4k~4k+3（各 512 字节），
    /// 0 = 禁止擦写，1 = 允许（RM 7.8.13）。
    pub fn protection(&self) -> u16 {
        pac::FLASH.slock().read().slock()
    }

    /// 设置 SLOCK 保护位图（改写需 BYPASS 解锁序列，RM 7.7）。
    ///
    /// 驱动自身的擦写操作每次都会临时全片解锁、完成后恢复全片加锁，
    /// 与该持久配置互不影响。
    pub fn set_protection(&mut self, mask: u16) {
        set_slock(mask);
    }

    // -----------------------------------------------------------------------
    // 编程（RM 7.3.3）
    // -----------------------------------------------------------------------

    /// 向 FLASH 地址写入 1 字节（RM 7.3.3 Byte 写步骤）。
    ///
    /// 只能将位由 1 写成 0，目标地址须已被擦除为 0xFF。操作期间从
    /// FLASH 执行时 CPU 停止取指，由硬件自动等待完成（RM 7.3.3）。
    pub fn write_u8(&mut self, addr: u32, data: u8) -> Result<(), Error> {
        self.check_range(addr, 1)?;
        self.prepare_op(OP_PROGRAM);
        // safety: 地址已核对在片内 FLASH 范围内；触发写为 RM 7.3.3
        // Step8 规定的编程操作。
        unsafe { (addr as *mut u8).write_volatile(data) };
        wait_busy();
        self.lock();
        Ok(())
    }

    /// 向 FLASH 地址写入半字（2 字节，小端，RM 7.3.3）。
    ///
    /// 地址须 2 对齐，否则返回 [`Error::Misaligned`]（硬件行为是 Hard
    /// Fault，RM 7.3）。
    pub fn write_u16(&mut self, addr: u32, data: u16) -> Result<(), Error> {
        self.check_range(addr, 2)?;
        if addr % 2 != 0 {
            return Err(Error::Misaligned);
        }
        self.prepare_op(OP_PROGRAM);
        // safety: 地址已核对范围与对齐；触发写为 RM 7.3.3 Step8 规定操作。
        unsafe { (addr as *mut u16).write_volatile(data) };
        wait_busy();
        self.lock();
        Ok(())
    }

    /// 向 FLASH 地址写入字（4 字节，小端，RM 7.3.3）。
    ///
    /// 地址须 4 对齐，否则返回 [`Error::Misaligned`]。
    pub fn write_u32(&mut self, addr: u32, data: u32) -> Result<(), Error> {
        self.check_range(addr, 4)?;
        if addr % 4 != 0 {
            return Err(Error::Misaligned);
        }
        self.prepare_op(OP_PROGRAM);
        // safety: 地址已核对范围与对齐；触发写为 RM 7.3.3 Step8 规定操作。
        unsafe { (addr as *mut u32).write_volatile(data) };
        wait_busy();
        self.lock();
        Ok(())
    }

    // -----------------------------------------------------------------------
    // 擦除（RM 7.3.1/7.3.2）
    // -----------------------------------------------------------------------

    /// 擦除 `addr` 所在的一个 Sector（512 字节，擦除后为 0xFF，RM 7.3.1）。
    ///
    /// `addr` 取 Sector 内任意地址，无需对齐。目标 Sector 受 SLOCK 保护
    /// 或 PC 落在其中时操作无效并置报警标志（RM 7.6），返回 `Ok(())`
    /// 但内容不变，可经 [`Flash::flag`] 查询；后一情形下须从 RAM 执行
    /// 或将代码移出待擦除 Sector。
    pub fn erase_sector(&mut self, addr: u32) -> Result<(), Error> {
        self.check_range(addr, 1)?;
        self.prepare_op(OP_SECTOR_ERASE);
        // safety: 地址已核对在片内 FLASH 范围内；向 Sector 内任意地址写
        // 0 为 RM 7.3.1 Step8 规定的擦除触发操作。
        unsafe { (addr as *mut u8).write_volatile(0) };
        wait_busy();
        self.lock();
        Ok(())
    }

    /// 全片擦除（RM 7.3.2）。擦除后全部 Sector 为 0xFF。
    ///
    /// 任一 Sector 受 SLOCK 保护时操作无效并置报警标志（RM 7.6.1）；
    /// 本操作执行前驱动会全片解锁，故正常情况下不受持久保护配置影响。
    ///
    /// 注意：RM 7.6.2 规定 PC 落在待擦写 Sector 内时操作无效——从
    /// FLASH 执行全片擦除（PC 必然落在某 Sector）按此规则会被拒绝并
    /// 置报警标志（手册未说明全片擦除是否豁免该规则）。**全片擦除应
    /// 从 RAM 中执行**（将本函数放入 RAM 段并在擦除期间不复用其所在
    /// Sector 的代码），待板测确认。
    pub fn erase_chip(&mut self) {
        self.prepare_op(OP_CHIP_ERASE);
        // safety: 地址 0 为片内 FLASH 起点；向其写 0 为 RM 7.3.2 Step8
        // 规定的全片擦除触发操作。
        unsafe { (0 as *mut u8).write_volatile(0) };
        wait_busy();
        self.lock();
    }

    // -----------------------------------------------------------------------
    // 报警中断（RM 7.8.9/7.8.10/7.8.11）
    // -----------------------------------------------------------------------

    /// 读取报警标志（IFR.IF0/IF1，RM 7.8.10）。
    pub fn flag(&self, flag: IntFlag) -> bool {
        let r = pac::FLASH.ifr().read();
        match flag {
            IntFlag::PcAddress => r.if0(),
            IntFlag::Protected => r.if1(),
        }
    }

    /// 清除报警标志（向 ICLR 对应位写 0 清除、写 1 无效；ICLR 不在
    /// BYPASS 解锁范围内，RM 7.7/7.8.11）。
    ///
    /// ICLR 是整字写寄存器，清除一个标志时另一标志位写 1，避免连带
    /// 清掉并发置位的另一个报警（写 1 无效，RM 7.8.11）。
    pub fn clear_flag(&mut self, flag: IntFlag) {
        match flag {
            IntFlag::PcAddress => pac::FLASH.iclr().write(|w| {
                w.set_iclr0(false);
                w.set_iclr1(true);
            }),
            IntFlag::Protected => pac::FLASH.iclr().write(|w| {
                w.set_iclr0(true);
                w.set_iclr1(false);
            }),
        }
    }

    /// 使能/禁止报警中断（CR.IE 位 0/1，改写需 BYPASS 序列，RM 7.8.9）。
    ///
    /// 中断向量：`crate::pac::Interrupt::FLASH_RAM`（IRQ 30）。
    pub fn enable_interrupt(&mut self, flag: IntFlag, enable: bool) {
        let bit: u8 = match flag {
            IntFlag::PcAddress => 0x01,
            IntFlag::Protected => 0x02,
        };
        let cur = pac::FLASH.cr().read().ie();
        let new = if enable { cur | bit } else { cur & !bit };
        if new != cur {
            set_ie(new);
        }
    }

    // -----------------------------------------------------------------------
    // 内部辅助
    // -----------------------------------------------------------------------

    /// 核对地址范围：`addr..addr+size` 须在片内 FLASH 容量内。
    ///
    /// 对齐校验由调用方按各自访问位宽完成（RM 7.3 的对齐要求只针对
    /// 半字/字访问）。
    fn check_range(&self, addr: u32, size: u32) -> Result<(), Error> {
        match addr.checked_add(size) {
            Some(end) if end <= self.capacity => Ok(()),
            _ => Err(Error::AddressOutOfRange),
        }
    }

    /// 擦写操作公共序：等空闲、设 OP、全片解锁（RM 7.3 各 Step1~7）。
    fn prepare_op(&mut self, op: u8) {
        wait_busy();
        set_op(op);
        set_slock(SLOCK_UNLOCK_ALL);
    }

    /// 操作完成后恢复全片加锁（SDK `flash.c` 同做法）。
    fn lock(&mut self) {
        set_slock(SLOCK_LOCK_ALL);
    }
}

impl ErrorType for Flash {
    type Error = Error;
}

impl ReadNorFlash for Flash {
    const READ_SIZE: usize = 1;

    fn read(&mut self, offset: u32, bytes: &mut [u8]) -> Result<(), Error> {
        if bytes.is_empty() {
            return Ok(());
        }
        // READ_SIZE = 1：任意偏移合法，只校验范围。
        self.check_range(offset, bytes.len() as u32)?;
        // safety: 范围已核对在片内 FLASH 内；FLASH 为存储映射的只读区，
        // 生命周期独立于 RAM，复制期间无并发擦写（调用方持有 &mut）。
        let src = unsafe { core::slice::from_raw_parts(offset as *const u8, bytes.len()) };
        bytes.copy_from_slice(src);
        Ok(())
    }

    fn capacity(&self) -> usize {
        self.capacity as usize
    }
}

impl NorFlash for Flash {
    const WRITE_SIZE: usize = 1;
    const ERASE_SIZE: usize = SECTOR_SIZE;

    fn write(&mut self, offset: u32, bytes: &[u8]) -> Result<(), Error> {
        if bytes.is_empty() {
            return Ok(());
        }
        // WRITE_SIZE = 1：任意偏移合法，只校验范围。
        self.check_range(offset, bytes.len() as u32)?;
        // 逐字节编程，每字节走完整擦写序列（BYPASS 解锁 + OP + SLOCK），
        // 吞吐较低；批量场景建议用 `write_u32` 按字写入。
        for (i, &b) in bytes.iter().enumerate() {
            self.write_u8(offset + i as u32, b)?;
        }
        Ok(())
    }

    fn erase(&mut self, from: u32, to: u32) -> Result<(), Error> {
        let sector = SECTOR_SIZE as u32;
        if from % sector != 0 || to % sector != 0 {
            return Err(Error::Misaligned);
        }
        if to < from || to > self.capacity {
            return Err(Error::AddressOutOfRange);
        }
        let mut addr = from;
        while addr < to {
            self.erase_sector(addr)?;
            addr += sector;
        }
        Ok(())
    }
}

/// 轮询 FLASH_CR.BUSY 至空闲（RM 7.3.1 Step9 等）。
///
/// 从 FLASH 执行时硬件自动等待完成，轮询立即返回；从 RAM 执行时此处
/// 阻塞至操作完成。寄存器读为 volatile，不会被优化掉。
fn wait_busy() {
    while pac::FLASH.cr().read().busy() {}
}

/// 向 FLASH_BYPASS 依次写入 0x5A5A、0xA5A5（RM 7.7）。
///
/// 调用方须保证两次写入之间没有其它写操作且不被中断打断——本驱动的
/// 全部调用点在 [`write_protected`] 的 PRIMASK 临界区内。
fn bypass() {
    pac::FLASH.bypass().write(|w| w.set_byseq(BYPASS_KEY0));
    pac::FLASH.bypass().write(|w| w.set_byseq(BYPASS_KEY1));
}

/// 在 PRIMASK 临界区内完成 BYPASS 解锁 + 一次受保护寄存器写，按 RM 7.7
/// Step4 回读校验、不一致重试；多次重试仍失败说明硬件异常，assert 暴露。
fn write_protected(write: impl Fn(), readback_ok: impl Fn() -> bool, what: &str) {
    if readback_ok() {
        return;
    }
    let ok = cortex_m::interrupt::free(|_| {
        for _ in 0..4 {
            bypass();
            write();
            if readback_ok() {
                return true;
            }
        }
        false
    });
    assert!(ok, "flash: {what} 写入校验失败");
}

/// 设置 FLASH_CR.OP（受保护寄存器，RM 7.8.9）。
fn set_op(op: u8) {
    write_protected(
        || pac::FLASH.cr().modify(|w| w.set_op(op)),
        || pac::FLASH.cr().read().op() == op,
        "FLASH_CR.OP",
    );
}

/// 设置 FLASH_CR.IE（受保护寄存器，RM 7.8.9）。
fn set_ie(ie: u8) {
    write_protected(
        || pac::FLASH.cr().modify(|w| w.set_ie(ie)),
        || pac::FLASH.cr().read().ie() == ie,
        "FLASH_CR.IE",
    );
}

/// 设置 FLASH_SLOCK（受保护寄存器，RM 7.8.13）。
fn set_slock(mask: u16) {
    write_protected(
        || pac::FLASH.slock().write(|w| w.set_slock(mask)),
        || pac::FLASH.slock().read().slock() == mask,
        "FLASH_SLOCK",
    );
}
