//! FLASH 控制器。
//!
//! 片内 FLASH 映射在 0x0000_0000 起的存储器窗口，按 Sector 擦除：每
//! Sector 512 字节（[`SECTOR_SIZE`]）。擦写由「设 `FLASH_CR.OP` 操作
//! 模式 → 向目标地址做存储器映射写触发 → 轮询 `BUSY`」完成；编程只能
//! 将位由 1 写成 0，写入前目标地址必须已被擦除为 0xFF
//! （[`Flash::write_u8`]/`write_u16`/`write_u32` 不检查该前提）；读操作
//! 任何时刻可用，数据小端存放（L110 RM 7.3.3/7.3.4、L021 RM 4.3.3/
//! 4.3.5）。
//!
//! 两种寄存器布局按后端 cfg 选择（AGENTS.md「HAL 源码布局与命名」），
//! 公开路径保持一致：
//!
//! - HC32L110（`flash_ddl_v3`，基址 0x4002_0000，RM 7 章）：时序型布局，
//!   八个 FLASH_Tx 擦写时序寄存器须按 HCLK 频率装载（HCLK 不为复位默认
//!   4 MHz 时必须先调 `Flash::configure_timing`，擦写要求 HCLK 1~32
//!   MHz，RM 7.4）；SLOCK 16 位；容量随料号不同（16/32 KB，容量寄存器
//!   读出，RM 26.3）；报警中断向量 `FLASH_RAM`（IRQ 30）；HCLK 超过
//!   24 MHz 时的读等待周期 `FLASH_CR.WAIT` 由 clock 模块在时钟切换时
//!   管理（RM 7.5），本驱动不操作该位。SDK `flash.c` 的中断位映射与
//!   RM 矛盾，本驱动按 RM 实现（差异台账
//!   `docs/sdk-doc-discrepancies/hc32l110.md`）。
//! - HC32L021（`flash_ddl_v1`，基址 0x4002_0000，RM 4 章）：紧凑型布局，
//!   无擦写时序寄存器（时序硬件固定，没有 `Flash::configure_timing`；
//!   读等待周期 `FLASH_CR.WAIT` 由 clock 模块在时钟切换时管理，RM 4.2.2）；
//!   SLOCK0 32 位；容量经 RM 23.3.3 容量寄存器读出（各料号 64 KB，
//!   128 Sector，RM 4.1）；报警中断向量
//!   `FLASH`（IRQ 30）。全片只读（`FLASH_CR.RO`）与读保护等级
//!   （`FLASH_LOCK_ST`）经 `Flash::set_read_only` / `Flash::protect_level`
//!   开放；连续编程（`FLASH_CR.CONTP`，RM 4.3.4，
//!   只能从 RAM 执行且期间禁止对 FLASH 读操作）与深度休眠低功耗
//!   （`FLASH_CR.DPSTB_EN`，复位即为 1，RM 4.4.2）不在本驱动范围。
//!   SDK `flash.h` 的中断使能/标志注释与 RM 矛盾，本驱动按 RM 实现
//!   （差异台账 `docs/sdk-doc-discrepancies/hc32l021.md`）。
//!
//! ## 编程与擦除语义（L110 RM 7.3、L021 RM 4.1/4.3）
//!
//! - 从 FLASH 内执行时，擦写期间 CPU 停止取指、硬件自动等待 BUSY 清零；
//!   从 RAM 执行时须软件轮询 BUSY（L110 RM 7.3.1~7.3.3、L021 RM
//!   4.3.1~4.3.3）。本驱动统一轮询 `wait_busy`，两种执行位置都安全。
//! - 对齐要求：半字写地址须 2 对齐、字写地址须 4 对齐，违例操作无效并
//!   使系统进入 Hard Fault；驱动在违例前返回 [`Error::Misaligned`]。
//! - 全片擦除**应从 RAM 中执行**：L021 手册明确从 FLASH 内执行时该操作
//!   被禁止（会擦除 PC 所在程序段，RM 4.3.2）；L110 手册未说明全片擦除
//!   是否豁免 PC 保护（RM 7.6.2），同样按从 RAM 执行处理，待板测确认。
//!
//! ## 擦写保护（L110 RM 7.6/7.8.13、L021 RM 4.2.3/4.4.6）
//!
//! SLOCK 的每个位保护 4 个 Sector（L110 16 位 = 64 Sector、L021 32 位
//! = 128 Sector），复位值 0 即全片受保护（L021 的外设复位也不影响该
//! 寄存器，RM 4.4.6）。每个擦写操作前驱动全片解锁、操作完成后恢复
//! 全片加锁；需要持久保护策略时用 [`Flash::protection`] /
//! [`Flash::set_protection`]。L021 的 SDK 页擦除/编程函数不触碰 SLOCK0
//! （由应用事先解锁；`FLASH_ChipErase` 自行全片解锁但不恢复），HAL 保持
//! 与 L110 驱动一致的「每操作解锁/恢复」默认（差异台账）。
//!
//! L021 另有全片只读位 `FLASH_CR.RO`（RM 4.3 注意：擦写前 RO 须为 0，
//! 完成后建议置 1）。本驱动不自动解除/恢复 RO，与 SDK 契约一致（SDK
//! 例程由应用显式调用 `FLASH_ReadOnlyDisable`/`Enable`）；厂商
//! `SystemInit` 会置 RO=1，HAL 默认初始化有意不复现（差异台账
//! `docs/sdk-doc-discrepancies/hc32l021.md`），沿用 SDK 启动代码的应用
//! 在擦写前须先调用 `Flash::set_read_only(false)`。
//! RO=1 时擦写无效并置报警标志，经 [`Flash::flag`] 查询。
//!
//! `FLASH_CR`、`FLASH_SLOCK(0)` 为受保护寄存器：改写前须向
//! `FLASH_BYPASS` 依次写入 0x5A5A、0xA5A5，两次写入之间不可插入其他写
//! 操作、不可被中断打断，且每次序列只允许改写一个寄存器（L110 RM
//! 7.7/7.8.12、L021 RM 4.2.3；`FLASH_ICLR`、`FLASH_BYPASS` 本身无需
//! 序列）。本驱动在 PRIMASK 临界区内完成序列与目标写，并回读校验、
//! 不一致重试。L021 的操作收尾额外把 `CR.OP` 恢复为读模式 0b00
//! （RM 4.4.2 OP 说明：进入深度睡眠前 OP 只能为 0b00，否则无法进入；
//! 擦写 BUSY 期间不允许改变 RC48M 频率配置 `RC48M_CR.FSEL`，中断程序
//! 须自行回避）。
//!
//! ## 报警中断（L110 RM 7.6/7.8.9~7.8.11、L021 RM 4.2.3/4.4.2/4.4.3）
//!
//! 擦写被 SLOCK/RO 保护拒绝、或 PC 落在待擦写 Sector 内时，操作无效
//! 并置报警标志。中断使能位 IE 与标志一一对应（IE 位 0 ↔ PC 地址
//! 报警、位 1 ↔ 保护报警；L110 RM 7.8.9 的 IE 位 5/位 6、L021 RM
//! 4.4.2 的 IE\[5\]/IE\[6\]）。
//! 标志清除向 `FLASH_ICLR` 对应位写 0（写 1 无效）。中断向量名两代
//! 不同：L110 `crate::pac::Interrupt::FLASH_RAM`、L021
//! `crate::pac::Interrupt::FLASH`（均为 IRQ 30）。

#[cfg(flash_ddl_v3)]
use crate::Hertz;
use crate::clock::{PeripheralGate, enable_peripheral};
use crate::pac;
use embedded_storage::nor_flash::{
    ErrorType, NorFlash, NorFlashError, NorFlashErrorKind, ReadNorFlash,
};

#[cfg(flash_ddl_v1)]
mod flash_v1;
#[cfg(flash_ddl_v3)]
mod flash_v3;

// 共用代码经 backend 别名调用两布局同名的寄存器操作（AGENTS.md：经
// 核对寄存器和硬件语义一致的操作可以共用）。
#[cfg(flash_ddl_v1)]
use self::flash_v1 as backend;
#[cfg(flash_ddl_v3)]
use self::flash_v3 as backend;

/// Sector 容量（字节）。L110：RM 7.1，64 Sector × 512 字节；L021：
/// RM 4.1，128 Sector × 512 字节。
pub const SECTOR_SIZE: usize = 512;

/// BYPASS 解锁序列键值（L110 RM 7.7、L021 RM 4.2.3）。
const BYPASS_KEY0: u16 = 0x5A5A;
const BYPASS_KEY1: u16 = 0xA5A5;

/// FLASH_CR.OP 操作编码：读（L021 收尾恢复用，RM 4.4.2；L110 编码同）。
#[cfg(flash_ddl_v1)]
const OP_READ: u8 = 0;

/// FLASH_CR.OP 操作编码（L110 RM 7.8.9、L021 RM 4.4.2，两代编码一致）。
const OP_PROGRAM: u8 = 1;
const OP_SECTOR_ERASE: u8 = 2;
const OP_CHIP_ERASE: u8 = 3;

/// FLASH 驱动错误。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Error {
    /// 地址超出片内 FLASH 容量（L110 容量随料号不同，见 [`Flash::capacity`]；
    /// L021 各料号 64 KB，RM 23.3.3）。
    AddressOutOfRange,
    /// 地址未按访问位宽对齐（L110 RM 7.3、L021 RM 4.1：半字 2 对齐、
    /// 字 4 对齐）。
    Misaligned,
    /// HCLK 不在 FLASH 擦写要求的 1~32 MHz 内（HC32L110，RM 7.4；L021
    /// 无时序装载，无此错误）。
    #[cfg(flash_ddl_v3)]
    HclkOutOfRange,
}

impl NorFlashError for Error {
    fn kind(&self) -> NorFlashErrorKind {
        match self {
            Error::AddressOutOfRange | Error::Misaligned => NorFlashErrorKind::OutOfBounds,
            #[cfg(flash_ddl_v3)]
            Error::HclkOutOfRange => NorFlashErrorKind::Other,
        }
    }
}

/// FLASH 报警标志（L110 RM 7.8.10 的 IF0/IF1、L021 RM 4.4.3 的
/// IFR.PC/PROT，两代语义一致）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum IntFlag {
    /// PC 地址报警——PC 落在待擦写 Sector 地址范围内，操作无效
    /// （L110 RM 7.6.2、L021 RM 4.2.3）。
    PcAddress,
    /// 保护报警——目标 Sector 被 SLOCK/RO 保护，或全片擦除时存在受保护
    /// Sector，操作无效（L110 RM 7.6.1、L021 RM 4.2.3）。
    Protected,
}

/// FLASH 控制器驱动。
///
/// 单例外设，经 [`Flash::steal`] 取得；门控（L110 PERI_CLKEN.Flash，
/// RM 3.5.8 位 31；L021 PERI_CLKEN0.FLASH，RM 6.6.9 位 31）在构造时
/// 开启。复位后该门控默认为开，且从 FLASH 取指不受其影响，开启只为
/// 显式对齐其余驱动的行为。L021 的门控关闭后 FLASH 配置寄存器不可写
/// （RM 6.6.9 位 31），`steal` 不依赖复位态、总是确保门控打开。
pub struct Flash {
    capacity: u32,
}

impl Flash {
    /// 取得 FLASH 驱动并开启其门控，同时缓存容量（L110 读 RM 26.3 容量
    /// 寄存器；L021 读 RM 23.3.3 容量寄存器，各料号 64 KB）。
    ///
    /// # Safety
    ///
    /// 单例外设，调用方须保证全程序只有一份实例在用。
    pub unsafe fn steal() -> Self {
        enable_peripheral(PeripheralGate::Flash, true);
        let capacity = backend::read_capacity();
        Self { capacity }
    }

    /// 片内 FLASH 容量（字节）。
    ///
    /// HC32L110 各料号为 16 KB（B4/C4）或 32 KB（B6/C6）；HC32L021 为
    /// 64 KB（128 Sector × 512 字节，RM 4.1）。
    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    /// 按 HCLK 频率装载擦写时序参数（HC32L110，RM 7.4 表 7-1）。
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
    #[cfg(flash_ddl_v3)]
    pub fn configure_timing(&mut self, hclk: Hertz) -> Result<(), Error> {
        const MIN_HZ: u32 = 1_000_000;
        const MAX_HZ: u32 = 32_000_000;
        let hz = hclk.0;
        if !(MIN_HZ..=MAX_HZ).contains(&hz) {
            return Err(Error::HclkOutOfRange);
        }
        flash_v3::configure_timing(hz);
        Ok(())
    }

    // -----------------------------------------------------------------------
    // 擦写保护（L110 RM 7.6/7.8.13、L021 RM 4.2.3/4.4.6）
    // -----------------------------------------------------------------------

    /// 读取 SLOCK 保护位图：位 k 保护 Sector 4k~4k+3（各 512 字节），
    /// 0 = 禁止擦写，1 = 允许（L110 RM 7.8.13，16 位）。
    #[cfg(flash_ddl_v3)]
    pub fn protection(&self) -> u16 {
        flash_v3::slock_read()
    }

    /// 设置 SLOCK 保护位图（改写需 BYPASS 解锁序列，L110 RM 7.7）。
    ///
    /// 驱动自身的擦写操作每次都会临时全片解锁、完成后恢复全片加锁，
    /// 与该持久配置互不影响。
    #[cfg(flash_ddl_v3)]
    pub fn set_protection(&mut self, mask: u16) {
        flash_v3::slock_write(mask);
    }

    /// 读取 SLOCK0 保护位图：位 k 保护 Sector 4k~4k+3（各 512 字节，
    /// 共 128 Sector），0 = 禁止擦写，1 = 允许（L021 RM 4.4.6）。
    ///
    /// 复位值 0（全片保护）且外设复位不影响该寄存器。
    #[cfg(flash_ddl_v1)]
    pub fn protection(&self) -> u32 {
        flash_v1::slock_read()
    }

    /// 设置 SLOCK0 保护位图（改写需 BYPASS 解锁序列，L021 RM 4.2.3）。
    ///
    /// 驱动自身的擦写操作每次都会临时全片解锁、完成后恢复全片加锁，
    /// 与该持久配置互不影响。
    #[cfg(flash_ddl_v1)]
    pub fn set_protection(&mut self, mask: u32) {
        flash_v1::slock_write(mask);
    }

    // -----------------------------------------------------------------------
    // 全片只读与读保护等级（L021，RM 4.2.3/4.4.2/4.4.7）
    // -----------------------------------------------------------------------

    /// 设置全片只读（FLASH_CR.RO，改写需 BYPASS 序列，RM 4.4.2）。
    ///
    /// RO=1 时整个 FLASH 只读，编程与擦除操作无效并置报警标志
    /// （[`IntFlag::Protected`]，RM 4.2.3 全片擦写保护）。RM 4.3 建议在
    /// 擦写完成后置 1 防止误写。厂商 `SystemInit` 会置 RO=1，HAL 的
    /// `init` 默认不复现（差异台账）；沿用 SDK 启动代码的应用在擦写前
    /// 须先 `set_read_only(false)`（RM 4.3 注意：擦写前 RO 须为 0）。
    #[cfg(flash_ddl_v1)]
    pub fn set_read_only(&mut self, enable: bool) {
        flash_v1::set_ro(enable);
    }

    /// 读取 FLASH 读保护等级（FLASH_LOCK_ST，只读，RM 4.4.7）。
    ///
    /// 0~3 对应 Level0~Level3（RM 4.2.3 数据读出保护）：Level0 ISP/SWD
    /// 可读写（从其他等级降级时内容强制擦除）；Level1 数据不可读出，
    /// ISP/SWD 可降级；Level2 数据不可读出，仅 ISP 可降级（SWD 禁止）；
    /// Level3 仅可一次编程（ISP/SWD 均禁止）。等级由编程工具配置，软件
    /// 只能读取。
    #[cfg(flash_ddl_v1)]
    pub fn protect_level(&self) -> u8 {
        flash_v1::protect_level()
    }

    // -----------------------------------------------------------------------
    // 编程（L110 RM 7.3.3、L021 RM 4.3.3）
    // -----------------------------------------------------------------------

    /// 向 FLASH 地址写入 1 字节（L110 RM 7.3.3、L021 RM 4.3.3 Byte 写
    /// 步骤）。
    ///
    /// 只能将位由 1 写成 0，目标地址须已被擦除为 0xFF。操作期间从
    /// FLASH 执行时 CPU 停止取指，由硬件自动等待完成。
    pub fn write_u8(&mut self, addr: u32, data: u8) -> Result<(), Error> {
        self.check_range(addr, 1)?;
        self.prepare_op(OP_PROGRAM);
        // safety: 地址已核对在片内 FLASH 范围内；触发写为 RM 7.3.3/
        // 4.3.3 Step7 规定的编程操作。
        unsafe { (addr as *mut u8).write_volatile(data) };
        wait_busy();
        self.finish_op();
        Ok(())
    }

    /// 向 FLASH 地址写入半字（2 字节，小端，L110 RM 7.3.3、L021 RM 4.3.3）。
    ///
    /// 地址须 2 对齐，否则返回 [`Error::Misaligned`]（硬件行为是 Hard
    /// Fault，L110 RM 7.3、L021 RM 4.1）。
    pub fn write_u16(&mut self, addr: u32, data: u16) -> Result<(), Error> {
        self.check_range(addr, 2)?;
        if addr % 2 != 0 {
            return Err(Error::Misaligned);
        }
        self.prepare_op(OP_PROGRAM);
        // safety: 地址已核对范围与对齐；触发写为 RM 7.3.3/4.3.3 Step7
        // 规定操作。
        unsafe { (addr as *mut u16).write_volatile(data) };
        wait_busy();
        self.finish_op();
        Ok(())
    }

    /// 向 FLASH 地址写入字（4 字节，小端，L110 RM 7.3.3、L021 RM 4.3.3）。
    ///
    /// 地址须 4 对齐，否则返回 [`Error::Misaligned`]。
    pub fn write_u32(&mut self, addr: u32, data: u32) -> Result<(), Error> {
        self.check_range(addr, 4)?;
        if addr % 4 != 0 {
            return Err(Error::Misaligned);
        }
        self.prepare_op(OP_PROGRAM);
        // safety: 地址已核对范围与对齐；触发写为 RM 7.3.3/4.3.3 Step7
        // 规定操作。
        unsafe { (addr as *mut u32).write_volatile(data) };
        wait_busy();
        self.finish_op();
        Ok(())
    }

    // -----------------------------------------------------------------------
    // 擦除（L110 RM 7.3.1/7.3.2、L021 RM 4.3.1/4.3.2）
    // -----------------------------------------------------------------------

    /// 擦除 `addr` 所在的一个 Sector（512 字节，擦除后为 0xFF，L110
    /// RM 7.3.1、L021 RM 4.3.1）。
    ///
    /// `addr` 取 Sector 内任意地址，无需对齐。目标 Sector 受 SLOCK/RO
    /// 保护或 PC 落在其中时操作无效并置报警标志（RM 7.6/4.2.3），返回
    /// `Ok(())` 但内容不变，可经 [`Flash::flag`] 查询；后一情形下须从
    /// RAM 执行或将代码移出待擦除 Sector。
    pub fn erase_sector(&mut self, addr: u32) -> Result<(), Error> {
        self.check_range(addr, 1)?;
        self.prepare_op(OP_SECTOR_ERASE);
        // safety: 地址已核对在片内 FLASH 范围内；向 Sector 内任意地址写
        // 0 为 L110 RM 7.3.1/L021 RM 4.3.1 Step7 规定的擦除触发操作。
        unsafe { (addr as *mut u8).write_volatile(0) };
        wait_busy();
        self.finish_op();
        Ok(())
    }

    /// 全片擦除（L110 RM 7.3.2、L021 RM 4.3.2）。擦除后全部 Sector 为
    /// 0xFF。
    ///
    /// 任一 Sector 受 SLOCK 保护时操作无效并置报警标志（L110 RM 7.6.1、
    /// L021 RM 4.2.3）；本操作执行前驱动会全片解锁，故正常情况下不受
    /// 持久保护配置影响。
    ///
    /// 注意：**应从 RAM 中执行**。L021 手册明确从 FLASH 内执行时该操作
    /// 被禁止（会擦除 PC 所在程序段，RM 4.3.2）；L110 手册未说明全片
    /// 擦除是否豁免 PC 保护（RM 7.6.2 规定 PC 落在待擦写 Sector 内时
    /// 操作无效），待板测确认。将本函数放入 RAM 段并在擦除期间不复用
    /// 其所在 Sector 的代码。
    pub fn erase_chip(&mut self) {
        self.prepare_op(OP_CHIP_ERASE);
        // safety: 地址 0 为片内 FLASH 起点；向其写 0 为 L110 RM 7.3.2/
        // L021 RM 4.3.2 Step7 规定的全片擦除触发操作。
        unsafe { (0 as *mut u8).write_volatile(0) };
        wait_busy();
        self.finish_op();
    }

    // -----------------------------------------------------------------------
    // 报警中断（L110 RM 7.8.9~7.8.11、L021 RM 4.4.2~4.4.4）
    // -----------------------------------------------------------------------

    /// 读取报警标志（L110 IFR.IF0/IF1，RM 7.8.10；L021 IFR.PC/PROT，
    /// RM 4.4.3）。
    pub fn flag(&self, flag: IntFlag) -> bool {
        match flag {
            IntFlag::PcAddress => backend::flag_pc(),
            IntFlag::Protected => backend::flag_protected(),
        }
    }

    /// 清除报警标志（向 ICLR 对应位写 0 清除、写 1 无效，L021 的 ICLR
    /// 为只写寄存器、读出恒为 1，RM 4.4.4；ICLR 不在 BYPASS 解锁范围内，
    /// L110 RM 7.7/7.8.11、L021 RM 4.2.3）。
    ///
    /// ICLR 是整字写寄存器，清除一个标志时另一标志位写 1，避免连带
    /// 清掉并发置位的另一个报警（写 1 无效）。
    pub fn clear_flag(&mut self, flag: IntFlag) {
        match flag {
            IntFlag::PcAddress => backend::clear_pc(),
            IntFlag::Protected => backend::clear_protected(),
        }
    }

    /// 使能/禁止报警中断（CR.IE 位 0/1，改写需 BYPASS 序列，L110
    /// RM 7.8.9、L021 RM 4.4.2）。
    ///
    /// 中断向量：L110 `crate::pac::Interrupt::FLASH_RAM`、L021
    /// `crate::pac::Interrupt::FLASH`（IRQ 30）。
    ///
    /// 并发注意：本函数对 CR.IE 做非原子读-改-写（手册未说明并发改写
    /// 语义）；与中断上下文并发改另一使能位时须由调用方串行化，否则
    /// 陈旧读数会覆盖并发写入的位。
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
    /// 对齐校验由调用方按各自访问位宽完成（L110 RM 7.3、L021 RM 4.1 的
    /// 对齐要求只针对半字/字访问）。
    fn check_range(&self, addr: u32, size: u32) -> Result<(), Error> {
        match addr.checked_add(size) {
            Some(end) if end <= self.capacity => Ok(()),
            _ => Err(Error::AddressOutOfRange),
        }
    }

    /// 擦写操作公共序：等空闲、设 OP、全片解锁（L110 RM 7.3、L021
    /// RM 4.3 各 Step1~6）。
    fn prepare_op(&mut self, op: u8) {
        wait_busy();
        set_op(op);
        backend::unlock_all();
    }

    /// 操作完成后恢复全片加锁（SDK `flash.c` 同做法）。L021 同时把
    /// CR.OP 恢复为读模式 0b00（RM 4.4.2 OP 说明：进入深度睡眠前 OP
    /// 只能为 0b00，否则无法进入）。
    fn finish_op(&mut self) {
        #[cfg(flash_ddl_v1)]
        set_op(OP_READ);
        backend::lock_all();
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

/// 轮询 FLASH_CR.BUSY 至空闲（L110 RM 7.3.1 Step9、L021 RM 4.3.1
/// Step8 等）。
///
/// 从 FLASH 执行时硬件自动等待完成，轮询立即返回；从 RAM 执行时此处
/// 阻塞至操作完成。寄存器读为 volatile，不会被优化掉。
fn wait_busy() {
    while pac::FLASH.cr().read().busy() {}
}

/// 向 FLASH_BYPASS 依次写入 0x5A5A、0xA5A5（L110 RM 7.7、L021 RM 4.2.3）。
///
/// 调用方须保证两次写入之间没有其它写操作且不被中断打断——本驱动的
/// 全部调用点在 [`write_protected`] 的 PRIMASK 临界区内。
fn bypass() {
    pac::FLASH.bypass().write(|w| w.set_byseq(BYPASS_KEY0));
    pac::FLASH.bypass().write(|w| w.set_byseq(BYPASS_KEY1));
}

/// 在 PRIMASK 临界区内完成 BYPASS 解锁 + 一次受保护寄存器写，按 L110
/// RM 7.7 Step4 / L021 RM 4.2.3 步骤 4 回读校验、不一致重试；多次重试
/// 仍失败说明硬件异常，assert 暴露。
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

/// 设置 FLASH_CR.OP（受保护寄存器，L110 RM 7.8.9、L021 RM 4.4.2）。
fn set_op(op: u8) {
    write_protected(
        || pac::FLASH.cr().modify(|w| w.set_op(op)),
        || pac::FLASH.cr().read().op() == op,
        "FLASH_CR.OP",
    );
}

/// 设置 FLASH_CR.IE（受保护寄存器，L110 RM 7.8.9、L021 RM 4.4.2）。
fn set_ie(ie: u8) {
    write_protected(
        || pac::FLASH.cr().modify(|w| w.set_ie(ie)),
        || pac::FLASH.cr().read().ie() == ie,
        "FLASH_CR.IE",
    );
}
