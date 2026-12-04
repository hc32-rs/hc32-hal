//! HSI2C 寄存器后端：DDL v1 布局（HC32L021 的 `HSI2C` 实例）。
//!
//! 基地址 0x4000_BC00（RM 17.5.1），主机侧寄存器组：
//!
//! | 偏移 | 寄存器 | 访问 | 说明 |
//! | --- | --- | --- | --- |
//! | 0x010 | `MCR` | RW | 主机控制（`MEN`/`RST`/`DBGEN`） |
//! | 0x014 | `MSR` | RO | 主机状态（`TDF`/`RDF`/`SDF`/`NDF`/`ALF`/…） |
//! | 0x018 | `MIER` | RW | 主机中断使能 |
//! | 0x01C | `MSCR` | WO | 主机状态清除（**写 1 清除**，写 0 无效） |
//! | 0x024 | `MCFGR1` | RW | 主机配置 1（`PRESCALE`/`AUTOSTOP`/…） |
//! | 0x028 | `MCFGR2` | RW | 主机配置 2（`BUSIDLE`/`FILTSCL`/`FILTSDA`） |
//! | 0x02C | `MCFGR3` | RW | 主机配置 3（`PINLOW`） |
//! | 0x030 | `MCCR0` | RW | 主机时钟配置 0（普通模式时序） |
//! | 0x034 | `MCCR1` | RW | 主机时钟配置 1（高速模式时序） |
//! | 0x038 | `MTDR` | WO | 主机发送数据（`CMD` + `DATA`） |
//! | 0x03C | `MRDR` | RO | 主机接收数据（`DATA` + `RXEMPTY`） |
//! | 0x040 | `MDMR` | RW | 主机数据匹配 |
//!
//! 寄存器语义要点（逐条对照 RM 17.5）：
//!
//! - `MCR.RST`（位 1）：置位复位**所有**主机逻辑与寄存器（`MCR` 除外），
//!   因此软件复位后必须重新下发时序配置再置 `MEN`（RM 17.5.2）。
//! - `MCFGR1`/`MCFGR2`/`MCFGR3`：**仅当主机被禁用时**才可修改
//!   （RM 17.5.6/17.5.7/17.5.8 的说明栏），故配置顺序为「复位 → 配置 →
//!   使能」。
//! - `MCCR0`/`MCCR1`：主机使能后不可更改（RM 17.5.9/17.5.10 说明栏）。
//! - `MSCR`：**写 1 清除**对应标志位，写 0 无效（RM 17.5.5）。PAC 的
//!   `write()` 从 0 起写，未置位的位即「不清除」，语义正确。
//! - `MTDR`：**只写**。`CMD`（位 10:8）选择命令，`DATA`（位 7:0）是
//!   8 位数据或地址字节（RM 17.5.11）。
//! - `MRDR`：**只读**。`RXEMPTY`（位 14）为 1 表示接收缓冲区为空
//!   （RM 17.5.12）。

use crate::pac;
use pac::hsi2c_ddl_v1::Hsi2c;
use pac::hsi2c_ddl_v1::regs::Msr;

/// `MTDR.CMD` 编码（RM 17.5.11 位 10:8）。
pub(crate) const CMD_TX_DATA: u8 = 0b000;
/// 接收 `DATA + 1` 字节。
pub(crate) const CMD_RX_DATA: u8 = 0b001;
/// 产生 STOP 条件。
pub(crate) const CMD_STOP: u8 = 0b010;
/// 接收并丢弃 `DATA + 1` 字节（数据不进接收缓冲区）。
pub(crate) const CMD_RX_DISCARD: u8 = 0b011;
/// 产生（重复）START 并发送 `DATA` 中的地址字节（期望 ACK）。
pub(crate) const CMD_START_TX: u8 = 0b100;

/// 主机时序参数（RM 17.3.3.4 表 17-1/17-3）。
///
/// 由 [`compute_timing`] 按目标波特率与 PCLK 推导；错误恢复时需要重新
/// 下发，故随驱动实例保存。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub(crate) struct Timing {
    /// `MCFGR1.PRESCALE`：PCLK 预分频指数（0~7，实际分频 2^PRESCALE）。
    pub(crate) prescale: u8,
    /// `MCCR0.CLKLO`：SCL 低电平周期数减 1。
    pub(crate) clklo: u8,
    /// `MCCR0.CLKHI`：SCL 高电平周期数减 1。
    pub(crate) clkhi: u8,
    /// `MCCR0.SETHOLD`：START/STOP 建立保持时间（周期数减 1）。
    pub(crate) sethold: u8,
    /// `MCCR0.DATAVD`：数据有效延迟（周期数减 1）。
    pub(crate) datavd: u8,
    /// `MCFGR2.FILTSCL`：SCL 数字毛刺滤波周期数。
    pub(crate) filtscl: u8,
    /// `MCFGR2.FILTSDA`：SDA 数字毛刺滤波周期数。
    pub(crate) filtsda: u8,
    /// 实际得到的 SCL 频率（Hz），供应用查询。
    pub(crate) baudrate: u32,
}

/// 数字毛刺滤波器关闭时的 `FILTSCL`/`FILTSDA` 取值。
///
/// RM 17.5.7：FILTSCL/FILTSDA「配置为 0 将禁用毛刺滤波器」。滤波周期
/// 不随 `PRESCALE` 缩放，置 0 时 `SCL_LATENCY` 固定为
/// `ROUNDDOWN((2 + 0) / 2^PRESCALE)`。
const FILTER_OFF: u8 = 0;

/// RM 表 17-3 的时序参数下限。
const MIN_CLKLO: u8 = 0x03;
const MIN_CLKHI: u8 = 0x01;
const MIN_SETHOLD: u8 = 0x02;
const MIN_DATAVD: u8 = 0x01;

/// `MCCR0` 四个时序字段的位宽上限（各 6 位，RM 17.5.9）。
///
/// `CLKLO`/`CLKHI`/`SETHOLD`/`DATAVD` 的位域分别是 `MCCR0` 的
/// 5:0/13:8/21:16/29:24，各 6 位。PAC 的 setter 会把超范围的值按
/// `& 0x3f` **静默截断**，因此推导阶段必须显式拒绝 > 63 的取值，
/// 否则实际写入寄存器的值与推导值不同、波特率也会偏离目标值。
const FIELD_MAX: u32 = 0x3F;

/// `CLKLO + CLKHI` 的档位上限。
///
/// 厂商 SDK 的 `HSI2C_MasterBaudRateSet`（`driver/src/hsi2c.c`）在搜索
/// 预分频档时用 `u32ClockCycle > (120u - u32SclLatency)` 拒绝过大的档
/// （其 `u32ClockCycle = CLKLO + CLKHI`），超出则把预分频加倍后重试。
/// 该上限与 `MCCR0` 的 6 位字段宽度对应（`CLKHI` 按占空比约取总和的
/// 一半、`CLKLO = 总和 - CLKHI`，两者都落在 0~63），RM 表 17-3 未列
/// 该条——它是厂商 SDK 自带的、防止字段溢出的隐含约束。
const MAX_CLOCK_CYCLE: u32 = 120;

/// 按目标波特率推导主机时序参数。
///
/// 推导过程与 RM 17.3.3.4 的公式一致，并与厂商 SDK 的
/// `HSI2C_MasterBaudRateSet`（`driver/src/hsi2c.c`）同源：
///
/// - `t_SCL = (CLKHI + CLKLO + 2 + SCL_LATENCY) × 2^PRESCALE`
///   （RM 表 17-1），`SCL_LATENCY = ROUNDDOWN((2 + FILTSCL) / 2^PRESCALE)`
///   （RM 表 17-2）；
/// - 在 `PRESCALE = 0..7` 中取实际波特率与目标最接近的一档；
/// - 档位上限 `CLKLO + CLKHI ≤ 120 - SCL_LATENCY`（与 SDK 同源，
///   见 [`MAX_CLOCK_CYCLE`]）：超限时加大预分频重试；
/// - 高低电平分配后按 RM 表 17-3 的下限与上限校验：`CLKLO ≥ 3`、
///   `CLKHI ≥ 1`、`SETHOLD ≥ 2`、`DATAVD ≥ 1` 且
///   `DATAVD ≤ CLKLO - SDA_LATENCY - 1`；
/// - 最后校验四个字段都不超过 6 位（[`FIELD_MAX`]），超出即拒绝，
///   避免 PAC setter 静默截断（RM 17.5.9）。
///
/// 返回 `None` 表示当前 PCLK 下无法得到满足 RM 约束的时序（例如目标
/// 波特率高于 `PCLK / 4`）。
pub(crate) fn compute_timing(pclk: u32, baudrate: u32) -> Option<Timing> {
    if pclk == 0 || baudrate == 0 {
        return None;
    }

    // 逐个预分频档搜索：divider = 2^prescale。
    let mut best: Option<(u32, u8, u32, u32, u32)> = None; // 误差, prescale, sum, latency, divider
    let mut divider: u32 = 1;
    for prescale in 0..8u8 {
        let latency = (2 + u32::from(FILTER_OFF)) / divider;
        // 一个 SCL 周期占用的 I2C 功能时钟周期数（四舍五入）。
        let cycles = ((10u64 * pclk as u64) / (baudrate as u64 * divider as u64) + 5) / 10;
        let cycles = cycles as u32;
        // CLKLO + CLKHI = 周期数 - 2 - SCL_LATENCY（RM 表 17-1）。
        let sum = cycles.saturating_sub(2 + latency);
        // RM 表 17-3：CLKLO ≥ 3 且 CLKHI ≥ 1，故总和至少 4。
        if sum < (MIN_CLKLO as u32 + MIN_CLKHI as u32) {
            divider = divider.saturating_mul(2);
            continue;
        }
        // 档位上限：CLKLO + CLKHI ≤ 120 - SCL_LATENCY（厂商 SDK 同源
        // 约束）。超限时加大预分频重试——否则取到的 CLKLO/CLKHI 会超出
        // `MCCR0` 的 6 位字段宽度而被 PAC 静默截断。
        if sum > MAX_CLOCK_CYCLE.saturating_sub(latency) {
            divider = divider.saturating_mul(2);
            continue;
        }
        let calculated = (pclk / divider) / (sum + 2 + latency);
        let error = calculated.abs_diff(baudrate);
        if best.is_none_or(|(best_error, ..)| error < best_error) {
            best = Some((error, prescale, sum, latency, divider));
            if error == 0 {
                break;
            }
        }
        divider = divider.saturating_mul(2);
    }

    let (_error, prescale, sum, latency, divider) = best?;
    // 一个 SCL 周期占用的 I2C 功能时钟周期数（用于分配保持/有效延迟）。
    let period = pclk / baudrate / divider;
    if period == 0 {
        return None;
    }

    // 高电平先取 (sum - latency) / 2，再按「高电平不超过周期 52%」收敛
    // （与 SDK 的分配策略一致，保证低电平长于高电平）。
    let limit = sum.saturating_sub(52 * period / 100).saturating_add(1);
    let mut clkhi = sum.saturating_sub(latency) / 2;
    while clkhi > limit {
        if clkhi > u32::from(MIN_CLKHI) {
            clkhi -= 1;
        } else {
            break;
        }
    }
    if clkhi < u32::from(MIN_CLKHI) {
        clkhi = u32::from(MIN_CLKHI);
    }
    let clklo = sum.checked_sub(clkhi)?;
    if clklo < u32::from(MIN_CLKLO) || clkhi >= clklo {
        // 低电平必须长于高电平且不小于下限，否则该档不可用。
        return None;
    }

    let sethold = (period / 2).saturating_sub(1).max(u32::from(MIN_SETHOLD));
    let datavd = (period / 4).saturating_sub(1).max(u32::from(MIN_DATAVD));
    // SDA_LATENCY 与 SCL_LATENCY 同式（FILTSDA 同为 0）。
    let sda_latency = (2 + u32::from(FILTER_OFF)) / divider;
    if datavd > clklo.saturating_sub(sda_latency).saturating_sub(1) {
        // RM 表 17-3：DATAVD 的上限无法满足（高波特率下 CLKLO 太小）。
        return None;
    }

    // 字段位宽校验：四个字段各 6 位，超范围会被 PAC setter 静默截断
    // （RM 17.5.9）。宁可拒绝该档，也不写入被截断的值。
    if clklo > FIELD_MAX || clkhi > FIELD_MAX || sethold > FIELD_MAX || datavd > FIELD_MAX {
        return None;
    }

    // 实际波特率按**最终写入寄存器的值**计算。
    let actual = (pclk / divider) / (clklo + clkhi + 2 + latency);
    Some(Timing {
        prescale,
        clklo: clklo as u8,
        clkhi: clkhi as u8,
        sethold: sethold as u8,
        datavd: datavd as u8,
        filtscl: FILTER_OFF,
        filtsda: FILTER_OFF,
        baudrate: actual,
    })
}

/// 主机软件复位。
///
/// RM 17.5.2：置 `MCR.RST` 复位所有内部主机逻辑与寄存器（`MCR` 除外），
/// 复位立即生效且保持到软件清除，无需最小延迟。复位期间 `MEN` 必须为 0。
pub(crate) fn reset_master(regs: &Hsi2c) {
    regs.mcr().write(|w| {
        w.set_men(false);
        w.set_rst(true);
        w.set_dbgen(false);
    });
    regs.mcr().write(|w| {
        w.set_men(false);
        w.set_rst(false);
        w.set_dbgen(false);
    });
}

/// 下发时序与配置寄存器（要求主机处于禁用状态）。
///
/// 顺序对应 RM 17.4.1 的主机发送/接收流程步骤 3：`MCFGR1`（预分频）→
/// `MCFGR2`（滤波与总线空闲）→ `MCFGR3`（引脚低超时）→ `MCCR0`
/// （时序）。
///
/// `pin_low` 为 `MCFGR3.PINLOW` 的取值（12 位）：0 表示禁用引脚低超时
/// （RM 17.5.8），非 0 时同时置 `MCFGR1.TIMECFG`，使 SCL 与 SDA 都纳入
/// 监视（RM 17.3.3.5）。
pub(crate) fn apply_config(regs: &Hsi2c, timing: &Timing, pin_low: u16) {
    regs.mcfgr1().write(|w| {
        w.set_prescale(timing.prescale);
        // 自动 STOP 关闭：STOP 由发送缓冲区的命令显式产生，重复 START
        // 才能插入（RM 17.5.6）。
        w.set_autostop(false);
        // NACK 正常处理：NACK 置 MSR.NDF（RM 17.3.3.5）。
        w.set_ignack(false);
        // 引脚低超时：TIMECFG 置位时 SDA 也纳入监视；PINLOW = 0 时
        // 该功能被禁用，诊断由软件超时承担（RM 17.5.8）。
        w.set_timecfg(pin_low != 0);
        // 接收数据不丢弃（RDMO = 0）。
        w.set_rdmo(false);
        // 数据匹配关闭（MATCFG = 0）。
        w.set_matcfg(0);
    });
    regs.mcfgr2().write(|w| {
        // 总线空闲超时关闭：主机使能后即认为总线空闲，繁忙与否由
        // MSR.BBF 判断（RM 17.3.3.2、17.5.7）。
        w.set_busidle(0);
        w.set_filtscl(timing.filtscl);
        w.set_filtsda(timing.filtsda);
        // 模拟滤波器旁路位保持复位值（0b1），与 SDK 的
        // `HSI2C_MASTER_FILTBPSDA_ENABLE`/`FILTBPSCL_ENABLE` 默认一致。
        w.set_filtbpsda(true);
        w.set_filtbpscl(true);
    });
    regs.mcfgr3().write(|w| {
        w.set_pinlow(pin_low);
    });
    regs.mccr0().write(|w| {
        w.set_clklo(timing.clklo);
        w.set_clkhi(timing.clkhi);
        w.set_sethold(timing.sethold);
        w.set_datavd(timing.datavd);
    });
}

/// 使能主机（`MCR.MEN = 1`）。
pub(crate) fn enable_master(regs: &Hsi2c) {
    regs.mcr().modify(|w| w.set_men(true));
}

/// 关闭主机使能（`MCR.MEN = 0`）。
///
/// RM 17.3.3.1：「所有发送完成后，应关闭 I2C 主机使能（MCR.MEN）」。
/// 关闭后主机不再监视总线、发送缓冲区被持续清空（RM 17.3.3.2），下次
/// 事务开始时须重新置位。
pub(crate) fn disable_master(regs: &Hsi2c) {
    regs.mcr().modify(|w| w.set_men(false));
}

/// 写发送命令（`MTDR` 为只写寄存器）。
///
/// `cmd` 为 `CMD_*` 之一，`data` 为随命令发送的 8 位数据或地址字节。
pub(crate) fn write_command(regs: &Hsi2c, cmd: u8, data: u8) {
    regs.mtdr().write(|w| {
        w.set_cmd(cmd);
        w.set_data(data);
    });
}

/// 读取主机状态。
pub(crate) fn read_status(regs: &Hsi2c) -> Msr {
    regs.msr().read()
}

/// 清除全部主机标志（`MSCR` 写 1 清除）。
pub(crate) fn clear_all_flags(regs: &Hsi2c) {
    regs.mscr().write(|w| {
        w.set_epc(true);
        w.set_sdc(true);
        w.set_ndc(true);
        w.set_alc(true);
        w.set_fec(true);
        w.set_pltc(true);
        w.set_dmc(true);
    });
}

/// 读取接收数据（`MRDR` 为只读寄存器）。
///
/// `None` 表示接收缓冲区为空（`MRDR.RXEMPTY = 1`，RM 17.5.12）。
pub(crate) fn read_rx_data(regs: &Hsi2c) -> Option<u8> {
    let rdr = regs.mrdr().read();
    if rdr.rxempty() {
        None
    } else {
        Some(rdr.data())
    }
}
