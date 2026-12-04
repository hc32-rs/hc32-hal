//! SYSCTRL 寄存器后端：DDL v2_3 布局（HC32L021 的 `SYSCTRL` 外设）。
//!
//! 基址 0x4002_1800（RM 6.6.1 寄存器表）。SYSCTRL0/SYSCTRL1 受 SYSCTRL2
//! 的 0x5A5A/0xA5A5 写序列保护（RM 6.2.3 各示例的"使能寄存器改写"
//! 步骤），每次写前都要重新解锁；RC48M_CR/RCL_CR/XTL_CR 与两个门控
//! 寄存器不在保护范围内，可直接读写。
//!
//! FLASH 等待周期走独立的 FLASH_BYPASS 解锁序列（RM 4.2.3）：0x5A5A、
//! 0xA5A5、写目标寄存器三步之间不得插入任何写操作，写后回读校验，
//! 不符则整组重来。解锁与目标写放在 PRIMASK 临界区内，避免中断处理
//! 器在两步之间插入写操作。
//!
//! 门控寄存器 PERI_CLKEN0/PERI_CLKEN1 只用读-改-写：复位值含置位的
//! 保留位（RM 6.6.9 复位值 0x8080_0000 的位 23 为 Reserved），整字写会
//! 把它清掉。
//!
//! 注意：本仓库的 RM markdown 转换稿把该复位值写成 7 位 `0x8080000`，
//! 原始 PDF（p.61）与 `hc32-ddl-data/svd/HC32L021.svd` 均为 8 位
//! `0x80800000`——转换稿丢了一位，按 7 位读会误判 FLASH 门控复位为关。
//! 按 0x8080_0000：位 31（FLASH）= 1，门控复位为**使能**；位 28（GPIO）
//! = 0，复位为关。

use crate::pac;
use pac::sysctrl_ddl_v2_3::regs;

/// 向 SYSCTRL2 依次写 0x5A5A、0xA5A5，解锁 SYSCTRL0/SYSCTRL1 的改写。
///
/// SDK 用 16 位写（`WRITE_REG16`），本后端写整字且高 16 位（保留位）
/// 为 0；与本仓库其他 SYSCTRL 后端（v4 的 CR3）一致。
#[inline(always)]
fn unlock() {
    pac::SYSCTRL.sysctrl2().write(|w| w.set_sysctrl2(0x5A5A));
    pac::SYSCTRL.sysctrl2().write(|w| w.set_sysctrl2(0xA5A5));
}

/// 解锁后读-改-写 SYSCTRL0（CLKSW/HCLK_PRS 与三个振荡器使能位）。
pub(crate) fn modify_sysctrl0(f: impl FnOnce(&mut regs::Sysctrl0)) {
    cortex_m::interrupt::free(|_| {
        unlock();
        pac::SYSCTRL.sysctrl0().modify(f);
    });
}

/// 解锁后读-改-写 SYSCTRL1（EXTH_EN/EXTL_EN/SWD_USE_IO 等功能位）。
pub(crate) fn modify_sysctrl1(f: impl FnOnce(&mut regs::Sysctrl1)) {
    cortex_m::interrupt::free(|_| {
        unlock();
        pac::SYSCTRL.sysctrl1().modify(f);
    });
}

pub(crate) fn read_sysctrl0() -> regs::Sysctrl0 {
    pac::SYSCTRL.sysctrl0().read()
}

pub(crate) fn read_sysctrl1() -> regs::Sysctrl1 {
    pac::SYSCTRL.sysctrl1().read()
}

/// 整字写入 RC48M_CR（RM 6.2.2.2：出厂校准值"直接加载"到 RC48M_CR）。
///
/// 校准字含 FSEL[17:16]（4/6/32/48 MHz 档位）与 TRIMF/TRIMC，须整字
/// 写入，不能只改 FSEL。STABLE（位 31）只读，写 0 无影响。
pub(crate) fn write_rc48m_cr(word: u32) {
    pac::SYSCTRL.rc48m_cr().write_value(regs::Rc48mCr(word));
}

pub(crate) fn read_rc48m_cr() -> regs::Rc48mCr {
    pac::SYSCTRL.rc48m_cr().read()
}

/// 整字写入 RCL_CR（RM 6.6.6：TRIM[9:0] 与 MSEL[16]）。
///
/// 与 RC48M 同理，出厂校准值整字加载；低功耗档由调用方在字上或入
/// MSEL（SDK `RCL_CR_TRIM_LPM_*` 同做法）。
pub(crate) fn write_rcl_cr(word: u32) {
    pac::SYSCTRL.rcl_cr().write_value(regs::RclCr(word));
}

pub(crate) fn read_rcl_cr() -> regs::RclCr {
    pac::SYSCTRL.rcl_cr().read()
}

/// 读-改-写 XTL_CR（DRIVER/AMP_SEL/STARTUP 与停振检测位）。
pub(crate) fn modify_xtl_cr(f: impl FnOnce(&mut regs::XtlCr)) {
    pac::SYSCTRL.xtl_cr().modify(f);
}

pub(crate) fn read_xtl_cr() -> regs::XtlCr {
    pac::SYSCTRL.xtl_cr().read()
}

/// 读-改-写 PERI_CLKEN0（GPIO/FLASH 等 APB0/AHB 门控）。
pub(crate) fn modify_peri_clken0(f: impl FnOnce(&mut regs::PeriClken0)) {
    pac::SYSCTRL.peri_clken0().modify(f);
}

pub(crate) fn read_peri_clken0() -> regs::PeriClken0 {
    pac::SYSCTRL.peri_clken0().read()
}

/// 读-改-写 PERI_CLKEN1（CTIM0/CTIM1/CTRIM 门控）。
pub(crate) fn modify_peri_clken1(f: impl FnOnce(&mut regs::PeriClken1)) {
    pac::SYSCTRL.peri_clken1().modify(f);
}

pub(crate) fn read_peri_clken1() -> regs::PeriClken1 {
    pac::SYSCTRL.peri_clken1().read()
}

/// 打开 FLASH 控制器门控（PERI_CLKEN0.FLASH，位 31）。
///
/// RM 6.6.9 位 31 说明：门控关闭后 FLASH 配置寄存器不可写。复位值
/// 0x8080_0000 的位 31 为 1，即门控复位即为使能——这也是 SDK 的
/// `SYSCTRL_ClockInit` 与厂商 `SystemInit` 能在不开门控的情况下直接写
/// FLASH_BYPASS/FLASH_CR 的原因（见 docs/sdk-doc-discrepancies/hc32l021.md）。
///
/// 这里仍显式（幂等）开门控：应用或其他驱动可能先关掉该位，此时 SDK
/// 式的直接写会静默失效；HAL 每次写 FLASH 配置寄存器前都确保门控打开，
/// 不依赖复位态。幂等。
pub(crate) fn enable_flash_gate() {
    if !pac::SYSCTRL.peri_clken0().read().flash_en() {
        pac::SYSCTRL.peri_clken0().modify(|w| w.set_flash_en(true));
    }
}

/// 设置 FLASH_CR.WAIT 并回读校验（RM 4.2.2/4.2.3/4.4.1）。
///
/// `wait` 只允许 0（0~24 MHz）或 1（24~48 MHz），2/3 为禁止设置。
/// 写序列 0x5A5A → 0xA5A5 → 目标寄存器之间不得插入其他写操作，
/// 失败按 RM 步骤 4 整组重来。
pub(crate) fn set_flash_wait(wait: u8) {
    debug_assert!(wait <= 1, "FLASH_CR.WAIT 只允许 0/1（RM 4.4.1）");
    enable_flash_gate();
    if pac::FLASH.cr().read().wait() == wait {
        return;
    }
    cortex_m::interrupt::free(|_| {
        for _ in 0..4 {
            pac::FLASH.bypass().write(|w| w.set_byseq(0x5A5A));
            pac::FLASH.bypass().write(|w| w.set_byseq(0xA5A5));
            pac::FLASH.cr().modify(|w| w.set_wait(wait));
            if pac::FLASH.cr().read().wait() == wait {
                return;
            }
        }
        panic!("clock: FLASH_CR.WAIT 写入校验失败");
    });
}

/// 复位默认的系统时钟频率：RC48M 4 MHz、不分频。
///
/// RM 6.6.2 SYSCTRL0 复位值 0x0000_8001：RC48M_EN = 1、CLKSW = 0
/// （RC48M）、HCLK_PRS = 0（不分频）；RC48M_CR 上电复位即加载 4 MHz
/// 出厂校准值（RM 6.6.5）。厂商 `SystemCoreClock` 初值同为 4000000。
pub(crate) const DEFAULT_SYSCLK_HZ: u32 = 4_000_000;
