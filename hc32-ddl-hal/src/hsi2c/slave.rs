//! HSI2C 从机驱动（HC32L021，`hsi2c/ddl_v1`）。
//!
//! 从机寄存器组与主机逻辑相互独立（RM 17.3.4），但同一实例同一时刻只能
//! 由 [`super::Hsi2c`]（主机）或本驱动（从机）之一持有：[`super::Hsi2c::new`]
//! 会关闭从机模式，[`Hsi2cSlave::new`] 会关闭主机模式。
//!
//! # 工作方式
//!
//! 构造后从机即开始监听（`SCR0.SEN = 1`）。主机寻址到本机后，按地址字节的
//! R/W 位进入两种传输段之一，直到检测到 STOP（`SSR.SDF`）或重复 START
//! （`SSR.RSF`）为止（RM 17.3.4.1）：
//!
//! - 主机写（[`CommandKind::Write`]）：每收到一个字节硬件置 `SSR.RDF`，
//!   软件读 `SRDR` 取数；
//! - 主机读（[`CommandKind::Read`]）：每发送一个字节硬件置 `SSR.TDF`，
//!   软件写 `STDR` 送数，主机以 NACK 结束读取。
//!
//! **时钟延展三点全开**（`SCR1.ADRSTALL`/`RXSTALL`/`TXDSTALL`，RM
//! 17.3.4.3）：地址匹配之后、每个收到的字节之后、每个待发送的字节之后，
//! 硬件都拉低 SCL，直到软件读 `SASR`、读 `SRDR` 或写 `STDR`。因此轮询
//! 软件的快慢不会造成发送欠载或接收溢出（RM 17.3.4.5：`SSR.FEF` 只在
//! 关闭时钟延展时才会置位），软件的响应时间只受主机对时钟延展的容忍度
//! 约束。
//!
//! 地址匹配有一处**手册未说明的假设**：10 位地址有两个地址字节，本驱动
//! 假定 `AVF`（与地址延展）在最后一个地址字节之后才置位，且广播地址
//! 匹配同样置 `AVF`（RM 17.5.15/17.5.24 只定义了标志与 `RADDR` 布局，
//! 未写置位时机，见差异台账「从机地址匹配的标志置位时机」条目）。
//!
//! # API
//!
//! 三类操作各有「单步」与「阻塞」两种调用方式，单步版本是全部逻辑的
//! 唯一实现：
//!
//! | 操作 | 单步（可在中断里调用） | 阻塞 |
//! | --- | --- | --- |
//! | 等待地址匹配 | [`Hsi2cSlave::listen`] | [`Hsi2cSlave::blocking_listen`] |
//! | 主机读 | [`Hsi2cSlave::respond_to_read`] | [`Hsi2cSlave::blocking_respond_to_read`] |
//! | 主机写 | [`Hsi2cSlave::respond_to_write`] | [`Hsi2cSlave::blocking_respond_to_write`] |
//!
//! 单步调用每次最多处理一个事件并立即返回：无事可做为 `Pending`，完成
//! 一个动作为 `Sent`/`Padded`/`Stored`/`Dropped`，传输段结束为
//! `Finished`。进度由调用方的 `sent`/`received` 游标记录，驱动自身不保存
//! 传输状态，因此同一实例可以在中断里逐步推进。阻塞版本在循环里调用单步
//! 版本并汇总为 [`Transfer`]，每一步单独受 [`Config::timeout`] 约束。
//!
//! 典型的阻塞用法（寄存器风格的从机）：
//!
//! ```ignore
//! loop {
//!     let command = slave.blocking_listen()?;
//!     match command.kind {
//!         CommandKind::Write => {
//!             let transfer = slave.blocking_respond_to_write(&mut frame)?;
//!             // STOP 才算一次完整的写；重复 START 之后紧跟的是读阶段。
//!             if transfer.end == TransferEnd::Stop {
//!                 commit(&frame[..transfer.len]);
//!             }
//!         }
//!         CommandKind::Read => {
//!             slave.blocking_respond_to_read(&registers[..])?;
//!         }
//!     }
//! }
//! ```
//!
//! # 中断用法
//!
//! [`Hsi2cSlave::enable_interrupt`] 只打开外设侧的 `SIER` 使能位，NVIC
//! 侧（中断号 18 `HSI2C`）由调用方使能。中断处理函数里调用同样的单步
//! 操作：每一路中断都靠单步操作里的动作清标志（见 [`Interrupt`]）。
//! 驱动的方法都需要 `&mut self`，主线程与中断同时使用时须用临界区把
//! 整个驱动包起来（例如 `critical_section::Mutex<RefCell<_>>`）。
//!
//! # 传输段与标志
//!
//! 重复 START 和 STOP 只在「本机匹配了最后一个地址字节」时才置 `RSF`/
//! `SDF`（RM 17.5.15），所以这两个标志标记的是**本机传输段的边界**：
//!
//! - 单步操作看到 `RSF`/`SDF` 即清掉它们并以 `Finished` 返回结束方式
//!   （两者同时置位时取重复 START，因为它在时间上先于 STOP）；
//! - [`Hsi2cSlave::listen`] 在尚未匹配到地址时顺手清掉 `RSF`/`SDF`：
//!   监听期间到达的 STOP/重复 START 不属于本机的传输段，但已使能的
//!   `SDIE`/`RSIE` 中断需要清标志才会退出。
//!
//! # 缓冲区用尽
//!
//! - 主机写多于缓冲区容量：多出的字节被应答 ACK 后丢弃（计入
//!   [`Transfer::extra`]），驱动继续读 `SRDR` 直到传输段结束——否则接收
//!   延展会一直拉着 SCL；
//! - 主机读多于 `data` 的长度：每读一个字节补发一个 0xFF（SDA 释放时的
//!   总线电平），同样计入 `Transfer::extra`。
//!
//! # 不覆盖的范围
//!
//! - `SCR1.ACKSTALL` 软件逐字节 ACK/NACK（含地址 NACK、缓冲区满时回
//!   NACK）未实现，见差异台账「STAR 可写时机」条目；
//! - SMBus 报警地址匹配（`SCR1.SAEN`）未实现；
//! - 高速模式（`SCR1.HSMEN`）与忽略 NACK（`SCR1.IGNACK`）未实现；
//! - `SCR1.RXCFG = 1`（经 `SRDR` 读地址）与 `SCR1.TXCFG = 1`（发送前
//!   预填）未实现；
//! - 低功耗唤醒、DMA 未实现。

use core::time::Duration;

use embedded_hal::i2c::ErrorKind;

use super::{Hsi2cPeri, SclPin, SdaPin, hsi2c_v1};
use crate::clock::clocks;
use crate::gpio::Pull;
use crate::pac;
use crate::pac::hsi2c_ddl_v1::regs::Ssr;
use crate::peripheral::Peri;
use crate::time::PollTimeout;
use hsi2c_v1::SlaveSetup;

// ---------------------------------------------------------------------------
// 配置
// ---------------------------------------------------------------------------

/// I2C 地址（7 位或 10 位，右对齐）。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Address {
    /// 7 位地址，取值 `0x00..=0x7F`。
    SevenBit(u8),
    /// 10 位地址，取值 `0x000..=0x3FF`。
    TenBit(u16),
}

impl From<u8> for Address {
    fn from(value: u8) -> Self {
        Self::SevenBit(value)
    }
}

impl From<u16> for Address {
    fn from(value: u16) -> Self {
        Self::TenBit(value)
    }
}

impl Address {
    /// 是否为 10 位地址。
    pub const fn is_ten_bit(self) -> bool {
        matches!(self, Self::TenBit(_))
    }

    /// 取值是否在对应位数的合法范围内。
    const fn is_valid(self) -> bool {
        match self {
            Self::SevenBit(addr) => addr <= 0x7F,
            Self::TenBit(addr) => addr <= 0x3FF,
        }
    }

    /// 写入 `SADDR.ADDR0`/`ADDR1` 的字段值。
    ///
    /// RM 17.5.23：地址落在 `ADDR0[10:1]`/`ADDR1[26:17]` 字段（10 位地址
    /// 占满字段，7 位地址占字段低 7 位），寄存器位 0 不参与比较，因此
    /// 字段值就是地址本身。
    const fn raw(self) -> u16 {
        match self {
            Self::SevenBit(addr) => addr as u16,
            Self::TenBit(addr) => addr,
        }
    }

    /// 从 `SASR.RADDR` 解码匹配到的地址。
    ///
    /// RM 17.5.24：7 位模式下地址字节存放在 `RADDR[7:0]`，10 位模式下
    /// `RADDR[10:9]` 是地址的高 2 位、`RADDR[8:1]` 是地址的低 8 位；两种
    /// 模式下 R/W 位都存放在 `RADDR[0]`，所以地址都是 `RADDR >> 1`。
    const fn from_raddr(raddr: u16, ten_bit: bool) -> Self {
        if ten_bit {
            Self::TenBit(raddr >> 1)
        } else {
            Self::SevenBit((raddr >> 1) as u8)
        }
    }
}

/// 从机地址匹配方式（`SCR1.ADDRMODE`，RM 17.5.18）。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum AddrMatch {
    /// 只匹配一个地址（`SADDR.ADDR0`，`ADDRMODE = 0b000` 或 `0b001`）。
    One(Address),
    /// 匹配两个地址中任一个（`ADDR0` 或 `ADDR1`，`ADDRMODE = 0b010`~
    /// `0b101`）；两个地址可以一个是 7 位、一个是 10 位。
    Any(Address, Address),
    /// 匹配 `ADDR0..=ADDR1` 范围内的地址（`ADDRMODE = 0b110` 或
    /// `0b111`）。
    ///
    /// 两个端点须同为 7 位或同为 10 位，且下界不大于上界：RM 17.5.15 的
    /// `AM1F` 说明写明「`ADDR0 > ADDR1` 时 `AM1F` 将为 0」。
    Range(Address, Address),
}

impl AddrMatch {
    /// 换算为 `(SCR1.ADDRMODE, SADDR.ADDR0, SADDR.ADDR1)`。
    fn setup(self) -> Result<(u8, u16, u16), ConfigError> {
        match self {
            Self::One(addr) => {
                if !addr.is_valid() {
                    return Err(ConfigError::InvalidAddress);
                }
                Ok((u8::from(addr.is_ten_bit()), addr.raw(), 0))
            }
            Self::Any(addr0, addr1) => {
                if !addr0.is_valid() || !addr1.is_valid() {
                    return Err(ConfigError::InvalidAddress);
                }
                // RM 17.5.18 的四种组合：位 0 表示 ADDR0 是否为 10 位，
                // 高位区分两个地址位宽相同（都是 7 位 → 0b010、都是
                // 10 位 → 0b011）与不同（ADDR0 7 位 + ADDR1 10 位 →
                // 0b100、ADDR0 10 位 + ADDR1 7 位 → 0b101）。
                let same_width = addr0.is_ten_bit() == addr1.is_ten_bit();
                let base = if same_width { 0b010 } else { 0b100 };
                let mode = base | u8::from(addr0.is_ten_bit());
                Ok((mode, addr0.raw(), addr1.raw()))
            }
            Self::Range(lo, hi) => {
                if !lo.is_valid() || !hi.is_valid() {
                    return Err(ConfigError::InvalidAddress);
                }
                if lo.is_ten_bit() != hi.is_ten_bit() || lo.raw() > hi.raw() {
                    return Err(ConfigError::InvalidRange);
                }
                Ok((0b110 | u8::from(lo.is_ten_bit()), lo.raw(), hi.raw()))
            }
        }
    }
}

/// 从机的时序与毛刺滤波参数（`SCR2`，RM 17.5.19），单位为外设总线时钟
/// （PCLK）周期，不随主机预分频变化。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Timing {
    /// `SCR2.FILTEN`：使能从机的数字毛刺滤波器与输出延时计数器。默认
    /// `true`。
    ///
    /// RM 17.3.4.4：`FILTEN` 清除时下列参数全部禁用，从机直接按总线计时，
    /// 可能无法满足 I2C 规范的全部时序要求（例如标准/快速模式下的 SDA
    /// 最小保持时间）。检测到高速模式主机代码时硬件也会禁用这些参数。
    pub enable: bool,
    /// `SCR2.FILTSCL`：SCL 毛刺滤波周期数，0~15，0 表示关闭。
    pub filt_scl: u8,
    /// `SCR2.FILTSDA`：SDA 毛刺滤波周期数，0~15。RM 17.3.4.4 要求不小于
    /// `filt_scl`（原文留有「补偿 SDA 与 SCL 之间的板级偏移」的例外）；
    /// 本 HAL 不支持该例外，构造时一律拒绝 `filt_sda < filt_scl`。
    pub filt_sda: u8,
    /// `SCR2.DATAVD`：数据有效延迟，0~63。
    ///
    /// SDA 有效延迟为 `FILTSCL + DATAVD + 2` 个 PCLK 周期（RM 17.5.19），
    /// 必须小于 SCL 低电平的最小宽度（RM 17.3.4.4）。默认取值 0 对应
    /// 2 个 PCLK 周期：PCLK = 4 MHz 时为 500 ns，只够覆盖标准模式（低电平
    /// ≥ 4.7 µs）与快速模式（≥ 1.3 µs）；快速模式+（≥ 0.5 µs）需先提高
    /// PCLK。
    pub data_valid_delay: u8,
    /// `SCR2.CLKHOLD`：时钟保持时间，0~15。
    ///
    /// 时钟延展的最小保持时间为 `CLKHOLD + 3` 个 PCLK 周期（RM 17.5.19），
    /// 用于给外部采样 SDA 留出建立时间（RM 17.3.4.3）。
    pub clock_hold: u8,
}

impl Default for Timing {
    /// 滤波器与延时计数器开启、各参数取 0（与 SDK 从机轮询/中断例程的
    /// `HSI2C_SLAVE_FILTER_ON` 配置一致；低功耗例程为 `FILTER_OFF`）。
    fn default() -> Self {
        Self {
            enable: true,
            filt_scl: 0,
            filt_sda: 0,
            data_valid_delay: 0,
            clock_hold: 0,
        }
    }
}

/// HSI2C 从机配置。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Config {
    /// 地址匹配方式。
    pub addr: AddrMatch,
    /// 是否响应广播地址 `0x00`（`SCR1.GCEN`，RM 17.5.18）。
    ///
    /// 匹配到广播地址时 [`Command::address`] 为 `Address::SevenBit(0)`。
    pub general_call: bool,
    /// 时序与毛刺滤波参数。
    pub timing: Timing,
    /// SCL/SDA 的内部上拉。
    ///
    /// 默认 [`Pull::None`]：I2C 总线靠外部上拉电阻（RM 17.3.2）。板级上拉
    /// 不足时可改用 [`Pull::Up`]；本系列没有下拉寄存器，[`Pull::Down`]
    /// 会 panic。
    pub pull: Pull,
    /// 阻塞等待的超时上限。
    ///
    /// 阻塞操作每推进一步（匹配到地址、收发一个字节、传输段结束）都重新
    /// 计时，所以约束的是「两个事件之间」的等待。超时按轮询次数估算（见
    /// `crate::time` 的说明），不是精确墙钟时间。默认 1 s。
    pub timeout: Duration,
}

impl Config {
    /// 以单个地址构造配置，其余取默认值：不响应广播地址、滤波器开启、
    /// 引脚不上拉、超时 1 s。
    ///
    /// ```ignore
    /// let config = hsi2c::slave::Config::new(0x50u8); // 7 位地址
    /// let config = hsi2c::slave::Config::new(0x2AA); // 10 位地址
    /// ```
    pub fn new(addr: impl Into<Address>) -> Self {
        Self {
            addr: AddrMatch::One(addr.into()),
            general_call: false,
            timing: Timing::default(),
            pull: Pull::None,
            timeout: Duration::from_secs(1),
        }
    }

    /// 校验并换算为寄存器取值。
    fn setup(&self) -> Result<SlaveSetup, ConfigError> {
        let timing = &self.timing;
        // 字段位宽：FILTSCL/FILTSDA/CLKHOLD 各 4 位，DATAVD 6 位。PAC 的
        // setter 会把超范围的值静默截断，必须在构造期显式拒绝。
        if timing.filt_scl > 0x0F
            || timing.filt_sda > 0x0F
            || timing.clock_hold > 0x0F
            || timing.data_valid_delay > 0x3F
            || timing.filt_sda < timing.filt_scl
        {
            return Err(ConfigError::InvalidTiming);
        }
        let (addr_mode, addr0, addr1) = self.addr.setup()?;
        Ok(SlaveSetup {
            addr_mode,
            general_call: self.general_call,
            addr0,
            addr1,
            filten: timing.enable,
            filtscl: timing.filt_scl,
            filtsda: timing.filt_sda,
            datavd: timing.data_valid_delay,
            clkhold: timing.clock_hold,
        })
    }
}

/// 构造期错误。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ConfigError {
    /// 地址超出 7 位（`0x7F`）或 10 位（`0x3FF`）范围。
    InvalidAddress,
    /// 地址范围无效：[`AddrMatch::Range`] 的两个端点位数不同，或下界
    /// 大于上界。
    InvalidRange,
    /// 时序参数越界：`filt_scl`/`filt_sda`/`clock_hold` 大于 15、
    /// `data_valid_delay` 大于 63，或 `filt_sda` 小于 `filt_scl`。
    InvalidTiming,
}

// ---------------------------------------------------------------------------
// 错误
// ---------------------------------------------------------------------------

/// 从机错误。
///
/// 单步与阻塞操作返回错误之前都先复位从机（释放可能正在进行的时钟
/// 延展，回到监听状态），调用方可以直接重新 [`Hsi2cSlave::listen`]。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Error {
    /// 位错误（`SSR.BEF`）：从机正在驱动 SDA，采样到的值却与发出的不同。
    ///
    /// 多主机总线上的仲裁失败或总线故障都会表现为这一位。按 RM 17.5.15，
    /// 硬件此后忽略本次传输的其余部分；本驱动直接复位从机。
    BitError,
    /// 缓冲区错误（`SSR.FEF`）：发送欠载或接收溢出。
    ///
    /// 该标志只在关闭时钟延展时才会置位（RM 17.3.4.5、17.5.15），本驱动
    /// 延展三点全开，正常情况下不会出现。
    Buffer,
    /// 地址匹配后 `SASR.ANV = 1`，读出的地址无效（RM 17.5.24）。
    AddressInvalid,
    /// 阻塞等待超时。
    Timeout,
}

impl embedded_hal::i2c::Error for Error {
    fn kind(&self) -> ErrorKind {
        match self {
            // 从机发送时采样值与驱动值不一致，物理含义与主机的仲裁丢失相同。
            Error::BitError => ErrorKind::ArbitrationLoss,
            // 发送欠载/接收溢出属于缓冲区上溢。
            Error::Buffer => ErrorKind::Overrun,
            Error::AddressInvalid | Error::Timeout => ErrorKind::Other,
        }
    }
}

// ---------------------------------------------------------------------------
// 命令与结果
// ---------------------------------------------------------------------------

/// 主机对从机发起的命令类型（以主机为视角）。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum CommandKind {
    /// 主机写、从机接收（地址字节 R/W = 0）。
    Write,
    /// 主机读、从机发送（地址字节 R/W = 1）。
    Read,
}

/// 地址匹配后主机发起的命令。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Command {
    /// 命令类型。
    pub kind: CommandKind,
    /// 实际匹配到的地址。
    ///
    /// 取自 `SASR.RADDR`，地址范围匹配时是主机发出的那个地址；广播
    /// 地址为 `Address::SevenBit(0)`。
    pub address: Address,
}

/// 传输段的结束方式。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TransferEnd {
    /// 主机发出 STOP，事务结束。
    Stop,
    /// 主机发出重复 START，事务继续，随后是新的地址阶段。
    Restart,
}

/// 一次传输段的完成信息。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Transfer {
    /// 经过缓冲区的字节数：主机读方向是已写入发送寄存器的 `data` 字节数
    /// （口径见 [`Hsi2cSlave::respond_to_read`]），主机写方向是存入
    /// 缓冲区的字节数。
    pub len: usize,
    /// 传输段的结束方式。
    pub end: TransferEnd,
    /// 没有经过缓冲区的额外字节数：主机读方向为填充（0xFF）字节数，
    /// 主机写方向为缓冲区满之后被丢弃的字节数。
    pub extra: usize,
}

/// [`Hsi2cSlave::respond_to_read`] 单步调用的结果（主机读、从机发送）。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TransmitStep {
    /// 暂无可处理的事件。
    Pending,
    /// 已把 `data` 的下一个字节写入发送数据寄存器。
    Sent,
    /// `data` 已用完，已写入一个填充字节（0xFF）。
    Padded,
    /// 传输段结束。
    Finished(TransferEnd),
}

/// [`Hsi2cSlave::respond_to_write`] 单步调用的结果（主机写、从机接收）。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ReceiveStep {
    /// 暂无可处理的事件。
    Pending,
    /// 已把一个字节存入缓冲区。
    Stored,
    /// 缓冲区已满，收到的一个字节被丢弃。
    Dropped,
    /// 传输段结束。
    Finished(TransferEnd),
}

/// 从机中断源（`SIER`，RM 17.5.16）。
///
/// 每一路中断都由对应的 `SSR` 标志触发，标志要靠单步操作里的动作清除：
///
/// | 中断 | 清除动作 |
/// | --- | --- |
/// | [`Interrupt::AddressValid`] | [`Hsi2cSlave::listen`] 读 `SASR` |
/// | [`Interrupt::ReceiveData`] | [`Hsi2cSlave::respond_to_write`] 读 `SRDR` |
/// | [`Interrupt::TransmitData`] | [`Hsi2cSlave::respond_to_read`] 写 `STDR` |
/// | [`Interrupt::RepeatedStart`] / [`Interrupt::Stop`] | 单步操作经 `SSCR` 清标志 |
/// | [`Interrupt::BitError`] / [`Interrupt::BufferError`] | 单步操作复位从机后清标志 |
///
/// 由于时钟延展全开，中断挂起期间总线一直被本机拉住，处理函数应尽快
/// 推进单步操作。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Interrupt {
    /// 地址有效（`AVIE`，`SSR.AVF`）。
    AddressValid,
    /// 接收数据（`RDIE`，`SSR.RDF`）。
    ReceiveData,
    /// 发送数据（`TDIE`，`SSR.TDF`）。
    TransmitData,
    /// 重复 START（`RSIE`，`SSR.RSF`）。
    RepeatedStart,
    /// STOP（`SDIE`，`SSR.SDF`）。
    Stop,
    /// 位错误（`BEIE`，`SSR.BEF`）。
    BitError,
    /// 缓冲区错误（`FEIE`，`SSR.FEF`）。
    BufferError,
}

// ---------------------------------------------------------------------------
// 驱动
// ---------------------------------------------------------------------------

/// HSI2C 从机驱动。
///
/// 持有实例单例维持独占；寄存器访问经 PAC 全局常量。析构时关闭全部
/// 从机中断并复位从机，释放可能正在进行的时钟延展并停止响应地址。
pub struct Hsi2cSlave<'d> {
    /// 被独占持有的实例单例。
    #[allow(dead_code)]
    peri: Peri<'d, Hsi2cPeri>,
    /// 地址匹配方式，用来判定匹配到的地址是 7 位还是 10 位。
    addr: AddrMatch,
    /// 寄存器配置：出错或超时后复位从机时需要重新下发。
    setup: SlaveSetup,
    config: Config,
}

impl<'d> Hsi2cSlave<'d> {
    /// 接管实例并配置为 I2C 从机（含引脚复用、地址与时序参数），构造
    /// 完成即开始监听。
    ///
    /// 步骤（RM 17.4.3/17.4.4）：使能 `PERI_CLKEN0.HSI2C` → 配置 SCL/SDA
    /// 为开漏复用 → 关闭主机模式 → 软件复位从机 → 下发 `SCR1`/`SCR2`/
    /// `SADDR` → 关闭全部从机中断 → 置 `SCR0.SEN`。`SCR1`/`SCR2`/`SADDR`
    /// 仅在从机禁用时可改（RM 17.5.18/17.5.19/17.5.23），故配置排在复位
    /// 之后、使能之前。
    ///
    /// # Errors
    ///
    /// 地址、地址范围或时序参数越界时返回 [`ConfigError`]，不改动硬件。
    pub fn new(
        peri: Peri<'d, Hsi2cPeri>,
        scl: Peri<'d, impl SclPin>,
        sda: Peri<'d, impl SdaPin>,
        config: Config,
    ) -> Result<Self, ConfigError> {
        // 先校验并换算寄存器取值，失败时不动硬件。
        let setup = config.setup()?;

        super::init_bus(&*scl, &*sda, config.pull);
        let regs = pac::HSI2C;
        // 主机禁用：与 SDK `HSI2C_SlaveInit` 的「Slave enable, master
        // disable」一致，主机与从机不能同时占用同一实例。
        hsi2c_v1::disable_master(&regs);
        hsi2c_v1::reset_slave(&regs);
        hsi2c_v1::apply_slave_config(&regs, &setup);
        hsi2c_v1::reset_slave_interrupts(&regs);
        hsi2c_v1::enable_slave(&regs);

        Ok(Self {
            peri,
            addr: config.addr,
            setup,
            config,
        })
    }

    /// 使能一路从机中断。
    pub fn enable_interrupt(&mut self, interrupt: Interrupt) {
        hsi2c_v1::set_slave_interrupt(&pac::HSI2C, interrupt, true);
    }

    /// 关闭一路从机中断。
    pub fn disable_interrupt(&mut self, interrupt: Interrupt) {
        hsi2c_v1::set_slave_interrupt(&pac::HSI2C, interrupt, false);
    }

    /// 使能或关闭 HSI2C 通信电平选择（`GPIO_CTRL1.HSI2C_LSEL`，RM 7.3.8）。
    ///
    /// 作用范围与 DS Rev1.20 表 5-22 注 2 的冲突见
    /// [`super::Hsi2c::set_low_voltage_level`]；主机与从机共用同一个位。
    #[cfg(all(gpioaux_ddl_v1_3, peri_gpioaux))]
    pub fn set_low_voltage_level(&mut self, enable: bool) {
        super::set_hsi2c_lsel(enable);
    }

    /// 阻塞等待的超时预算。
    fn timeout(&self) -> PollTimeout {
        PollTimeout::new(self.config.timeout, clocks().pclk.0)
    }

    /// 复位从机并重新下发配置（错误或阻塞超时后的恢复）。
    ///
    /// `SCR0.RST` 复位从机逻辑（RM 17.5.14），本机正在进行的时钟延展随之
    /// 释放。复位后重新下发 `SCR1`/`SCR2`/`SADDR`，已打开的中断使能
    /// （`SIER`）原样恢复，从机回到监听状态。
    fn recover(&self) {
        let regs = pac::HSI2C;
        let interrupts = hsi2c_v1::read_slave_interrupts(&regs);
        hsi2c_v1::reset_slave(&regs);
        hsi2c_v1::apply_slave_config(&regs, &self.setup);
        hsi2c_v1::write_slave_interrupts(&regs, interrupts);
        hsi2c_v1::enable_slave(&regs);
    }

    /// 检查状态寄存器中的错误标志（RM 17.3.4.5）。
    fn check_error(status: &Ssr) -> Option<Error> {
        if status.bef() {
            Some(Error::BitError)
        } else if status.fef() {
            Some(Error::Buffer)
        } else {
            None
        }
    }

    /// 传输段的结束方式：重复 START 与 STOP 同时置位时取重复 START。
    fn transfer_end(status: &Ssr) -> TransferEnd {
        if status.rsf() {
            TransferEnd::Restart
        } else {
            TransferEnd::Stop
        }
    }

    /// 判定匹配到的地址是 7 位还是 10 位。
    ///
    /// 只匹配单一地址宽度时（`ADDR0`、地址范围）由配置直接决定；`ADDR0`
    /// 与 `ADDR1` 位宽不同的 [`AddrMatch::Any`] 按本次置位的匹配标志
    /// （`AM0F`/`AM1F`，RM 17.5.15）选择对应的那个。
    fn decode_address(&self, status: &Ssr, raddr: u16) -> Address {
        if status.gcf() {
            // 广播地址：RADDR 同样记录了地址字节 0x00，按 7 位地址解码。
            return Address::from_raddr(raddr, false);
        }
        let ten_bit = match self.addr {
            AddrMatch::One(addr) | AddrMatch::Range(addr, _) => addr.is_ten_bit(),
            AddrMatch::Any(addr0, addr1) => {
                if status.am1f() && !status.am0f() {
                    addr1.is_ten_bit()
                } else {
                    addr0.is_ten_bit()
                }
            }
        };
        Address::from_raddr(raddr, ten_bit)
    }

    // -----------------------------------------------------------------------
    // 单步操作
    // -----------------------------------------------------------------------

    /// 检查地址是否已匹配；未匹配时立即返回 `Ok(None)`。
    ///
    /// 地址匹配后硬件已在地址字节的 ACK 位之后拉低 SCL（`SCR1.ADRSTALL`），
    /// 本函数读 `SASR` 取得方向与地址，同时释放该延展。此后两个方向的
    /// 走向不同：
    ///
    /// - 主机写：总线随即继续，之后每个字节由接收延展接手；
    /// - 主机读：发送延展立即接手，SCL 继续被本机拉住，直到写入 `STDR`。
    ///
    /// 所以返回 `Some` 之后应当紧接着调用 [`Self::respond_to_read`] 或
    /// [`Self::respond_to_write`]。不打算响应某次命令时也要用空缓冲区
    /// 调用对应的 `respond_*` 把本段丢弃到结束，否则时钟延展会一直拉着
    /// 总线。
    ///
    /// 出错时先复位从机再返回错误。
    pub fn listen(&mut self) -> Result<Option<Command>, Error> {
        let regs = pac::HSI2C;
        let status = hsi2c_v1::read_slave_status(&regs);
        if let Some(error) = Self::check_error(&status) {
            self.recover();
            return Err(error);
        }
        if !status.avf() {
            // 监听期间的 STOP/重复 START 不属于本机的传输段，清掉即可。
            if status.rsf() || status.sdf() {
                hsi2c_v1::clear_slave_flags(&regs, status.rsf(), status.sdf());
            }
            return Ok(None);
        }
        // 地址延展期间总线被本机拉住，不可能有新的 STOP/重复 START 到达：
        // 已置位的 RSF/SDF 都是此前遗留的，先清再放行。
        hsi2c_v1::clear_slave_flags(&regs, status.rsf(), status.sdf());
        // 读 SASR：清除 AVF/AM0F/AM1F/GCF/SARF 并释放地址延展（RM 17.5.15）。
        let sasr = hsi2c_v1::read_slave_address(&regs);
        if sasr.anv() {
            self.recover();
            return Err(Error::AddressInvalid);
        }
        let raddr = sasr.raddr();
        Ok(Some(Command {
            // R/W 位始终存放在 RADDR[0]（RM 17.5.24）：1 表示主机读。
            kind: if raddr & 1 == 1 {
                CommandKind::Read
            } else {
                CommandKind::Write
            },
            address: self.decode_address(&status, raddr),
        }))
    }

    /// 推进一步主机读（从机发送）：`sent` 是已经从 `data` 取走的字节数，
    /// 由调用方在每段开始时置 0 并维护。
    ///
    /// 发送数据被请求时（`SSR.TDF = 1`）写入一个字节：`data` 用完后写入
    /// 填充字节 0xFF。检测到重复 START/STOP 时清除标志并返回 `Finished`。
    ///
    /// 返回值的字节数口径：`sent` 统计**写入 `STDR`** 的字节数。主机以
    /// NACK 结束读取时，最后写入的字节就是被读走但未应答的那一个，
    /// `sent` 等于主机读到的字节数（NACK 同时清掉 `TDF`，RM 17.5.15）。
    /// 主机若以 ACK + STOP 结束，`TDF` 保持置位并延展，本函数会在 STOP
    /// 到达前再写一个字节，`sent` 因此比主机实际读到的多 1（RM 17.5.18
    /// `TXCFG` 所述「可能导致额外的一个字被写入发送数据缓冲区」）。
    ///
    /// 出错时先复位从机再返回错误。
    pub fn respond_to_read(
        &mut self,
        data: &[u8],
        sent: &mut usize,
    ) -> Result<TransmitStep, Error> {
        let regs = pac::HSI2C;
        let status = hsi2c_v1::read_slave_status(&regs);
        if let Some(error) = Self::check_error(&status) {
            self.recover();
            return Err(error);
        }
        // 先响应发送请求：发送延展期间 SCL 被本机拉住，写入 STDR 才能释放。
        if status.tdf() {
            match data.get(*sent) {
                Some(&byte) => {
                    hsi2c_v1::write_slave_tx(&regs, byte);
                    *sent += 1;
                    return Ok(TransmitStep::Sent);
                }
                None => {
                    hsi2c_v1::write_slave_tx(&regs, TX_PADDING);
                    return Ok(TransmitStep::Padded);
                }
            }
        }
        if status.rsf() || status.sdf() {
            hsi2c_v1::clear_slave_flags(&regs, status.rsf(), status.sdf());
            return Ok(TransmitStep::Finished(Self::transfer_end(&status)));
        }
        Ok(TransmitStep::Pending)
    }

    /// 推进一步主机写（从机接收）：`received` 是已经存入缓冲区的字节数，
    /// 由调用方在每段开始时置 0 并维护。
    ///
    /// 收到数据时（`SSR.RDF = 1`）读出一个字节存入缓冲区；缓冲区已满则
    /// 读出后丢弃，以保证接收延展被释放。检测到重复 START/STOP 时清除
    /// 标志并返回 `Finished`。
    ///
    /// 出错时先复位从机再返回错误。
    pub fn respond_to_write(
        &mut self,
        buffer: &mut [u8],
        received: &mut usize,
    ) -> Result<ReceiveStep, Error> {
        let regs = pac::HSI2C;
        let status = hsi2c_v1::read_slave_status(&regs);
        if let Some(error) = Self::check_error(&status) {
            self.recover();
            return Err(error);
        }
        // 先取数据：接收延展期间 SCL 被本机拉住，读 SRDR 才能释放。
        if status.rdf() {
            // REMP = 1 表示寄存器为空，没有数据可取（读 SRDR 的动作已经
            // 释放接收延展），落到下面判断传输段是否结束。
            if let Some(byte) = hsi2c_v1::read_slave_rx(&regs) {
                if let Some(slot) = buffer.get_mut(*received) {
                    *slot = byte;
                    *received += 1;
                    return Ok(ReceiveStep::Stored);
                }
                return Ok(ReceiveStep::Dropped);
            }
        }
        if status.rsf() || status.sdf() {
            hsi2c_v1::clear_slave_flags(&regs, status.rsf(), status.sdf());
            return Ok(ReceiveStep::Finished(Self::transfer_end(&status)));
        }
        Ok(ReceiveStep::Pending)
    }

    // -----------------------------------------------------------------------
    // 阻塞操作
    // -----------------------------------------------------------------------

    /// 阻塞等待主机寻址，返回主机发起的命令。
    ///
    /// 返回时地址延展已经释放，应当紧接着调用
    /// [`Self::blocking_respond_to_read`] 或
    /// [`Self::blocking_respond_to_write`] 完成本段传输（不响应的命令用
    /// 空缓冲区丢弃，理由见 [`Self::listen`]）。
    ///
    /// # Errors
    ///
    /// 等待超过 [`Config::timeout`] 仍无地址匹配时返回 [`Error::Timeout`]
    /// 并复位从机：上一次命令若没有应答到传输段结束，本机可能仍在时钟
    /// 延展，复位可以释放总线并回到监听状态。从机错误标志见 [`Error`]。
    pub fn blocking_listen(&mut self) -> Result<Command, Error> {
        let mut timeout = self.timeout();
        loop {
            if let Some(command) = self.listen()? {
                return Ok(command);
            }
            if !timeout.tick() {
                self.recover();
                return Err(Error::Timeout);
            }
        }
    }

    /// 阻塞应答主机读：把 `data` 依次发给主机，直到主机结束读取。
    ///
    /// 主机读得比 `data` 长时每读一字节补发一个 0xFF。返回值见
    /// [`Transfer`]。
    ///
    /// # Errors
    ///
    /// 两个事件之间的等待超过 [`Config::timeout`] 时返回
    /// [`Error::Timeout`] 并复位从机，以释放本机可能正在进行的发送延展；
    /// 从机错误标志见 [`Error`]。
    pub fn blocking_respond_to_read(&mut self, data: &[u8]) -> Result<Transfer, Error> {
        let mut sent = 0usize;
        let mut extra = 0usize;
        let mut timeout = self.timeout();
        loop {
            match self.respond_to_read(data, &mut sent)? {
                TransmitStep::Finished(end) => {
                    return Ok(Transfer {
                        len: sent,
                        end,
                        extra,
                    });
                }
                TransmitStep::Sent => timeout = self.timeout(),
                TransmitStep::Padded => {
                    extra += 1;
                    timeout = self.timeout();
                }
                TransmitStep::Pending => {}
            }
            if !timeout.tick() {
                self.recover();
                return Err(Error::Timeout);
            }
        }
    }

    /// 阻塞应答主机写：把主机发来的数据存入缓冲区，直到主机结束写入。
    ///
    /// 主机写得比缓冲区长时，多出的字节被应答 ACK 后丢弃（计入
    /// [`Transfer::extra`]）。返回值见 [`Transfer`]。
    ///
    /// # Errors
    ///
    /// 两个事件之间的等待超过 [`Config::timeout`] 时返回
    /// [`Error::Timeout`] 并复位从机，以释放本机可能正在进行的接收延展；
    /// 从机错误标志见 [`Error`]。
    pub fn blocking_respond_to_write(&mut self, buffer: &mut [u8]) -> Result<Transfer, Error> {
        let mut received = 0usize;
        let mut extra = 0usize;
        let mut timeout = self.timeout();
        loop {
            match self.respond_to_write(buffer, &mut received)? {
                ReceiveStep::Finished(end) => {
                    return Ok(Transfer {
                        len: received,
                        end,
                        extra,
                    });
                }
                ReceiveStep::Stored => timeout = self.timeout(),
                ReceiveStep::Dropped => {
                    extra += 1;
                    timeout = self.timeout();
                }
                ReceiveStep::Pending => {}
            }
            if !timeout.tick() {
                self.recover();
                return Err(Error::Timeout);
            }
        }
    }
}

/// 主机读得比 `data` 长时补发的填充字节：SDA 释放时的总线电平。
const TX_PADDING: u8 = 0xFF;

impl Drop for Hsi2cSlave<'_> {
    /// 关闭全部从机中断并复位从机：释放可能正在进行的时钟延展，停止
    /// 响应地址，并封死「遗留状态标志 × 已使能中断」继续触发 HSI2C
    /// 中断的窗口（`SCR0.RST`/关 `SEN` 是否清除 `SIER` 与状态标志，
    /// 手册未说明，按不清除处理）。
    fn drop(&mut self) {
        let regs = pac::HSI2C;
        hsi2c_v1::reset_slave_interrupts(&regs);
        hsi2c_v1::reset_slave(&regs);
    }
}
