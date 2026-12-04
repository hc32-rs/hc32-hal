//! LPUART 寄存器后端：DDL v4 布局（HC32L021 的 `LPUART0`/`LPUART1`）。
//!
//! 基地址 0x4000_0000（LPUART0）与 0x4000_8000（LPUART1）
//! （RM 15.5.1）。寄存器组：
//!
//! | 偏移 | 寄存器 | 访问 | 说明 |
//! | --- | --- | --- | --- |
//! | 0x00 | `SBUF` | RW | 数据寄存器（`DATA` + `DATA8`） |
//! | 0x04 | `SCON` | RW | 控制寄存器 |
//! | 0x08 | `SADDR` | RW | 从机地址 |
//! | 0x0C | `SADEN` | RW | 从机地址掩码 |
//! | 0x10 | `ISR` | RO | 中断标志位 |
//! | 0x14 | `ICR` | WO | 中断标志位清除 |
//! | 0x18 | `SCNT` | RW | 波特率计数器 |
//! | 0x1C | `BSEL` | RW | 波特率产生方式 |
//! | 0x20 | `MODU` | RW | 9600/4800 波特率调制器 |
//!
//! 寄存器语义要点（逐条对照 RM 15.5）：
//!
//! - `ICR`：**写 0 清除**对应标志位、写 1 无效，**读出恒为 1**
//!   （RM 15.5.7）。因此不能用读-改-写（读回的值恒为 1，分不清哪些
//!   标志已置位），必须显式写全 5 个清除位：未置位的位写 1 表示
//!   「不清除」，要清除的位写 0。
//! - `ISR.TXE`：**只能由硬件清零**（RM 15.5.6），表示发送缓存为空、
//!   可以写入下一个字节；`ISR.TC` 由软件经 `ICR.TCCF` 清除。
//! - `SBUF`：写入为发送、读出为接收（RM 15.5.2）。
//! - `SCON.SCLKSEL`（位 12:11）：传输时钟 SCLK 来源，编码 0b00/0b01
//!   为 PCLK、0b10 为 XTL、0b11 为 RCL（RM 15.5.3）。本驱动只用 PCLK。
//! - `SCON.OVER`（位 10:9）：过采样分频，Mode1/3 下 0b00 = 16、
//!   0b01 = 8、0b10 = 4，0b11 禁止（RM 15.5.3）。
//! - `BSEL.BSEL`（位 1:0）：0b00/0b01 用 `OVER` 与 `SCNT` 产生波特率，
//!   0b10/0b11 是 SCLK = XTL 时的 9600/4800 调制方式（RM 15.5.9）。

use crate::pac::lpuart_ddl_v4::Lpuart;
use crate::time::PollTimeout;

use super::{Parity, StopBits};

/// `SCON.SM` 编码：Mode1，异步全双工 8 位帧无校验位（RM 15.5.3）。
const SM_MODE1: u8 = 0b01;
/// `SCON.SM` 编码：Mode3，异步全双工 8 位数据 + 校验位（RM 15.5.3）。
const SM_MODE3: u8 = 0b11;

/// `SCON.B8CONT` 编码：DATA8 由软件决定（无硬件校验，RM 15.5.3）。
const B8CONT_NONE: u8 = 0b00;
/// `SCON.B8CONT` 编码：硬件偶校验。
const B8CONT_EVEN: u8 = 0b01;
/// `SCON.B8CONT` 编码：硬件奇校验。
const B8CONT_ODD: u8 = 0b10;

/// `SCON.STOPBIT` 编码：1 位停止位。
const STOPBIT_1: u8 = 0b00;
/// `SCON.STOPBIT` 编码：1.5 位停止位。
const STOPBIT_1P5: u8 = 0b01;
/// `SCON.STOPBIT` 编码：2 位停止位。
const STOPBIT_2: u8 = 0b10;

/// `SCON.SCLKSEL` 编码：传输时钟取 PCLK（RM 15.5.3）。
const SCLKSEL_PCLK: u8 = 0b00;

/// `SCON.OVER` 编码：4 倍过采样（RM 15.5.3）。
///
/// 取 0b10（4 倍）而不是 0b00（16 倍）：Mode1 的波特率为
/// `f_SCLK / (OVER × SCNT)`（RM 15.3.4），`OVER × SCNT` 只能取
/// `OVER` 的整数倍，`OVER = 4` 时可取值的间隔最小（4 的整数倍），
/// 分辨率最高。厂商 SDK 的 `LPUART_Init` 同样固定用 `OVER = 0b10`。
const OVER_4X: u8 = 0b10;

/// `BSEL.BSEL` 编码：用 `OVER` 与 `SCNT` 产生波特率（RM 15.5.9）。
const BSEL_NORMAL: u8 = 0b00;

/// `ISR.RC` 位掩码。
pub(crate) const FLAG_RC: u32 = 1 << 0;
/// `ISR.TC` 位掩码。
pub(crate) const FLAG_TC: u32 = 1 << 1;
/// `ISR.FE` 位掩码。
pub(crate) const FLAG_FE: u32 = 1 << 2;
/// `ISR.PE` 位掩码。
pub(crate) const FLAG_PE: u32 = 1 << 4;
/// `ISR.CTSIF` 位掩码。
pub(crate) const FLAG_CTSIF: u32 = 1 << 5;

/// 波特率配置（`SCON.OVER` + `LPUART_SCNT`）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub(crate) struct Baud {
    /// `SCON.OVER` 编码。
    pub(crate) over: u8,
    /// `LPUART_SCNT` 波特率计数器。
    pub(crate) scnt: u16,
    /// 实际波特率（Hz）。
    pub(crate) baudrate: u32,
}

/// 按目标波特率计算 `OVER` 与 `SCNT`。
///
/// RM 15.3.4：Mode1 的波特率为 `f_SCLK / (OVER × SCNT)`。取
/// `OVER = 4`（见 [`OVER_4X`]），`SCNT = round(f_SCLK / (4 × baud))`。
///
/// 返回 `None` 表示当前 PCLK 下无法配置：`SCNT` 会超出 16 位（波特率
/// 过低）或取整后为 0（波特率高于 `PCLK / 4`）。
pub(crate) fn compute_baud(pclk: u32, baudrate: u32) -> Option<Baud> {
    if pclk == 0 || baudrate == 0 {
        return None;
    }
    let denom = 4u64 * baudrate as u64;
    // 四舍五入：SCNT = round(pclk / (4 × baud))。
    let scnt = (pclk as u64 + denom / 2) / denom;
    if scnt == 0 || scnt > u64::from(u16::MAX) {
        return None;
    }
    let actual = pclk / (4 * scnt as u32);
    Some(Baud {
        over: OVER_4X,
        scnt: scnt as u16,
        baudrate: actual,
    })
}

/// 配置 `SCON`（不含 `REN`）、`SCNT` 与 `BSEL`，并最后使能接收。
///
/// 顺序对照 RM 15.4.1/15.4.2 的操作步骤：`SCLKSEL` → `SM` →
/// `OVER` + `SCNT` → `STOPBIT`/`B8CONT` → 清 `ICR` → 置 `REN`。
///
/// `SCON` 用整字写而不是读-改-写：复位值 0x0000_0000，所有可写位都在
/// 本函数里显式赋值，未涉及的保留位写 0 与复位值一致。
pub(crate) fn configure(regs: &Lpuart, baud: &Baud, parity: Parity, stop_bits: StopBits) {
    let (sm, b8cont) = match parity {
        Parity::None => (SM_MODE1, B8CONT_NONE),
        Parity::Even => (SM_MODE3, B8CONT_EVEN),
        Parity::Odd => (SM_MODE3, B8CONT_ODD),
    };
    let stopbit = match stop_bits {
        StopBits::One => STOPBIT_1,
        StopBits::OnePointFive => STOPBIT_1P5,
        StopBits::Two => STOPBIT_2,
    };

    regs.scon().write(|w| {
        w.set_sm(sm);
        w.set_b8cont(b8cont);
        w.set_stopbit(stopbit);
        w.set_over(baud.over);
        w.set_sclksel(SCLKSEL_PCLK);
        // 接收使能最后单独置位（RM 15.4.2 步骤 8）。
        w.set_ren(false);
        // 单线半双工、多机地址识别、硬件流控均不使用。
        w.set_hdsel(false);
        w.set_adrdet(false);
        w.set_rtsen(false);
        w.set_ctsen(false);
        // 中断使能位默认全关，由驱动的 `enable_*_interrupt` 按需打开。
        w.set_rcie(false);
        w.set_tcie(false);
        w.set_txeie(false);
        w.set_peie(false);
        w.set_feie(false);
        w.set_ctsie(false);
    });
    regs.scnt().write(|w| w.set_scnt(baud.scnt));
    regs.bsel().write(|w| w.set_bsel(BSEL_NORMAL));
    // 清历史标志：ICR 写 0 清除（RM 15.4.1 步骤 7）。
    clear_flags(regs, FLAG_RC | FLAG_TC | FLAG_FE | FLAG_PE | FLAG_CTSIF);
    // 最后使能接收。
    regs.scon().modify(|w| w.set_ren(true));
}

/// 清除 `ISR` 标志。
///
/// `ICR` 是**写 0 清除、写 1 无效**的只写寄存器（RM 15.5.7），因此
/// 必须显式写全 5 个清除位：`flags` 中列出的位写 0（清除），未列出的
/// 位写 1（无效，不清除）。
pub(crate) fn clear_flags(regs: &Lpuart, flags: u32) {
    regs.icr().write(|w| {
        w.set_rccf(flags & FLAG_RC == 0);
        w.set_tccf(flags & FLAG_TC == 0);
        w.set_fecf(flags & FLAG_FE == 0);
        w.set_pecf(flags & FLAG_PE == 0);
        w.set_ctsifcf(flags & FLAG_CTSIF == 0);
    });
}

/// 等 `ISR.TXE = 1`（发送缓存空，可写下一个字节）。
pub(crate) fn wait_txe(regs: &Lpuart, timeout: &mut PollTimeout) -> bool {
    loop {
        if regs.isr().read().txe() {
            return true;
        }
        if !timeout.tick() {
            return false;
        }
    }
}

/// 等 `ISR.TC = 1`（本帧发送完成）。
pub(crate) fn wait_tc(regs: &Lpuart, timeout: &mut PollTimeout) -> bool {
    loop {
        if regs.isr().read().tc() {
            return true;
        }
        if !timeout.tick() {
            return false;
        }
    }
}

/// 等 `ISR.RC = 1`（接收到一帧）。
pub(crate) fn wait_rc(regs: &Lpuart, timeout: &mut PollTimeout) -> bool {
    loop {
        if regs.isr().read().rc() {
            return true;
        }
        if !timeout.tick() {
            return false;
        }
    }
}

/// 读 `SBUF` 的数据字节。
pub(crate) fn read_data(regs: &Lpuart) -> u8 {
    regs.sbuf().read().data()
}

/// 写 `SBUF` 的数据字节（`DATA8 = 0`，Mode1 下该位写入无效）。
pub(crate) fn write_data(regs: &Lpuart, byte: u8) {
    regs.sbuf().write(|w| {
        w.set_data(byte);
        w.set_data8(false);
    });
}
