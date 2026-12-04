//! LPUART0/1 驱动（HC32L021，`lpuart/ddl_v4`）。
//!
//! LPUART 是低功耗同步异步收发器，基地址 0x4000_0000（LPUART0）与
//! 0x4000_8000（LPUART1）（RM 15.5.1）。它与 HC32L110 的 `lpuart/ddl_v1`
//! 是**不同的 IP**：本系列的波特率发生器在 LPUART 内部（`SCNT`/`BSEL`/
//! `MODU`，RM 15.3.4），不占用任何定时器；L110 的 LPUART 靠基本定时器的
//! TOG 输出产生波特率。因此本驱动独立成模块，不并入 [`crate::uart`]
//! （后者是 HC32L110 专用，整模块按 `feature = "hc32l110"` 门控）。
//!
//! 本驱动实现**阻塞收发**与**中断骨架**：
//!
//! - 波特率配置（`SCON.OVER` + `LPUART_SCNT`）；
//! - 阻塞发送/接收（带超时，错误类型映射到 `embedded-hal-nb` 的
//!   [`embedded_hal_nb::serial::ErrorKind`]）；
//! - `embedded-hal-nb` 的 `serial::Write`/`serial::Read` 实现；
//! - 中断绑定宏 [`bind_lpuart_v4_interrupt!`] 与收发中断使能/关闭开关。
//!
//! 五位中断使能（`SCON` 的 `RCIE`/`TCIE`/`TXEIE`/`FEIE`/`PEIE`，RM 15.5.3
//! 都是同一寄存器的普通 RW 位）在**未拆分**的 [`Lpuart`] 上即可全部开关；
//! 拆分成 [`LpuartTx`]/[`LpuartRx`] 后，发送侧提供 `TXEIE`/`TCIE`、接收侧
//! 提供 `RCIE`/`FEIE`/`PEIE`，寄存器语义与未拆分句柄完全一致。
//!
//! # 工作模式与帧格式
//!
//! - 无校验（[`Parity::None`]）：Mode1（`SCON.SM = 0b01`），帧为
//!   起始位 + 8 位数据 + 停止位（RM 15.3.3.3）；
//! - 有校验（[`Parity::Even`]/[`Parity::Odd`]）：Mode3
//!   （`SCON.SM = 0b11`），第 9 位为硬件计算的校验位
//!   （`SCON.B8CONT = 0b01`/`0b10`，RM 表 15-2）。
//!
//! 停止位长度由 [`StopBits`] 选择（`SCON.STOPBIT`，RM 15.5.3）。
//!
//! # 阻塞发送的节拍
//!
//! 发送按「等 `TXE` → 写 `SBUF` → 等 `TC` → 清 `TC`」逐字节进行，
//! 与 RM 15.4.1 的步骤 8~10 和 SDK 的 `LPUART_TransmitPoll` 一致：
//! `TC` 只由软件清除，若不等本帧发送完成就继续写下一字节，无法区分
//! 「本帧完成」与「上一帧遗留的 `TC`」。代价是发送不流水化。
//!
//! # 不覆盖的范围
//!
//! - 传输时钟 SCLK 只用 PCLK（`SCON.SCLKSEL = 0b00`）：XTL/RCL 时钟源
//!   与 XTL 下的 9600/4800 波特率调制方式（`BSEL`/`MODU`）未实现；
//! - 单线半双工（`SCON.HDSEL`）、硬件流控（`RTSEN`/`CTSEN`）、多机
//!   通讯地址识别（`ADRDET`/`SADDR`/`SADEN`）未实现；
//! - 中断驱动的状态机与回调通道未实现（只有绑定骨架与中断开关）；
//! - 不做 DMA。

mod lpuart_v4;

use core::time::Duration;

use crate::clock::{self, PeripheralGate, clocks};
use crate::gpio::{self, Pull};
use crate::pac;
use crate::peripheral::Peri;
use crate::time::PollTimeout;

use lpuart_v4::Baud;

// ---------------------------------------------------------------------------
// 配置
// ---------------------------------------------------------------------------

/// 校验方式。
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum Parity {
    /// 无校验：Mode1，8 位数据帧（RM 15.3.3.3）。
    #[default]
    None,
    /// 硬件偶校验：Mode3，第 9 位为硬件计算的偶校验位（RM 表 15-2）。
    Even,
    /// 硬件奇校验：Mode3，第 9 位为硬件计算的奇校验位（RM 表 15-2）。
    Odd,
}

/// 停止位长度。
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum StopBits {
    /// 1 位停止位。
    #[default]
    One,
    /// 1.5 位停止位。
    OnePointFive,
    /// 2 位停止位。
    Two,
}

/// LPUART 配置。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Config {
    /// 目标波特率（Hz）。
    ///
    /// 实际波特率为 `f_PCLK / (4 × SCNT)`，`SCNT` 取四舍五入值，因此
    /// 与目标值有量化误差；实际值见 [`Lpuart::baudrate`]。波特率高于
    /// `PCLK / 4` 或低到 `SCNT` 超出 16 位时构造失败
    /// （[`ConfigError::InvalidBaudrate`]）。
    pub baudrate: u32,
    /// 校验方式。
    pub parity: Parity,
    /// 停止位长度。
    pub stop_bits: StopBits,
    /// RX 引脚内部上/下拉。
    ///
    /// 默认 [`Pull::Up`]：RM 15.4.2 步骤 1 要求「配置 RXD 为输入并使能
    /// 上拉电阻」。本系列没有下拉寄存器，[`Pull::Down`] 会 panic。
    pub rx_pull: Pull,
    /// TX 引脚内部上/下拉。
    pub tx_pull: Pull,
    /// 单次等待（等 `TXE`/`TC`/`RC`）的超时上限。
    ///
    /// 超时按轮询次数估算（见 `crate::time` 的说明），不是精确墙钟
    /// 时间。默认值 100 ms 对 9600 baud 以上的波特率足够。
    pub timeout: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            baudrate: 115_200,
            parity: Parity::None,
            stop_bits: StopBits::One,
            rx_pull: Pull::Up,
            tx_pull: Pull::None,
            timeout: Duration::from_millis(100),
        }
    }
}

/// 构造期错误。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ConfigError {
    /// 目标波特率在当前 PCLK 下无法配置。
    InvalidBaudrate,
}

// ---------------------------------------------------------------------------
// 错误
// ---------------------------------------------------------------------------

/// 收发错误。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Error {
    /// 帧错误（`ISR.FE`）：接收帧的停止位无效（RM 15.3.5）。
    Frame,
    /// 奇偶校验错误（`ISR.PE`）：硬件校验不通过（RM 15.5.6）。
    Parity,
    /// 等待超时。
    Timeout,
}

impl embedded_hal_nb::serial::Error for Error {
    fn kind(&self) -> embedded_hal_nb::serial::ErrorKind {
        match self {
            Error::Frame => embedded_hal_nb::serial::ErrorKind::FrameFormat,
            Error::Parity => embedded_hal_nb::serial::ErrorKind::Parity,
            // `embedded-hal-nb` 的串口错误类型没有超时类别。
            Error::Timeout => embedded_hal_nb::serial::ErrorKind::Other,
        }
    }
}

// ---------------------------------------------------------------------------
// 实例能力
// ---------------------------------------------------------------------------

/// LPUART0/1 实例能力。
#[allow(private_bounds)]
pub trait Instance: crate::peripheral::PeripheralType + 'static {
    /// PAC 寄存器块。
    fn regs() -> pac::lpuart_ddl_v4::Lpuart;

    /// 外设时钟门控位（`PERI_CLKEN0.LPUART0`/`LPUART1`，RM 6.6.9）。
    fn gate() -> PeripheralGate;
}

/// LPUART 发送引脚。
pub trait TxPin<T: Instance>: crate::gpio::Pin {
    /// `PINxx_SEL` 复用编号（AF1~AF7）。
    ///
    /// 取值来自 DS Rev1.20 表 3-2 的端口复用表（该表第一列表头写作
    /// `AF0`，实际对应引脚名，功能列自 `AF1` 起，与 RM 7.5.4.1 的
    /// `SEL` 编码 `0b001 = AF1` 一致，详见差异台账）。
    fn af(&self) -> u8;
}

/// LPUART 接收引脚。
pub trait RxPin<T: Instance>: crate::gpio::Pin {
    /// `PINxx_SEL` 复用编号（AF1~AF7）。
    fn af(&self) -> u8;
}

// ---------------------------------------------------------------------------
// 驱动
// ---------------------------------------------------------------------------

/// LPUART0/1 全双工驱动。
pub struct Lpuart<'d, T: Instance> {
    /// 持有实例单例维持独占；寄存器访问经 PAC 全局常量。
    #[allow(dead_code)]
    peri: Peri<'d, T>,
    config: Config,
    baud: Baud,
}

/// LPUART 发送半部。
pub struct LpuartTx<'d, T: Instance> {
    #[allow(dead_code)]
    peri: Peri<'d, T>,
    config: Config,
}

/// LPUART 接收半部。
pub struct LpuartRx<'d, T: Instance> {
    #[allow(dead_code)]
    peri: Peri<'d, T>,
    config: Config,
}

impl<'d, T: Instance> Lpuart<'d, T> {
    /// 接管实例并配置为全双工串口（含波特率与引脚复用）。
    ///
    /// 步骤（RM 15.4.1/15.4.2）：使能 `PERI_CLKEN0.LPUARTx` → 配置
    /// TXD 为输出、RXD 为输入并上拉 → 配置 `SCON`/`SCNT` → 清 `ICR`
    /// → 置 `REN` 使能接收。
    ///
    /// # Errors
    ///
    /// 目标波特率在当前 PCLK 下无法配置时返回
    /// [`ConfigError::InvalidBaudrate`]。
    pub fn new(
        peri: Peri<'d, T>,
        tx: Peri<'d, impl TxPin<T>>,
        rx: Peri<'d, impl RxPin<T>>,
        config: Config,
    ) -> Result<Self, ConfigError> {
        // 先算波特率再动硬件，错误路径不留下副作用。
        let pclk = clocks().pclk.0;
        let baud =
            lpuart_v4::compute_baud(pclk, config.baudrate).ok_or(ConfigError::InvalidBaudrate)?;

        // 门控：PERI_CLKEN0.LPUARTx（RM 6.6.9），幂等。
        clock::enable_peripheral(T::gate(), true);
        // 引脚复用：TX 输出、RX 输入并上拉（RM 15.4.1/15.4.2 步骤 1）。
        // TX 输出脚先把输出锁存置高再切 DIR，避免切输出的瞬间把 TXD
        // 拉低（接收端会误判为起始位）。
        gpio::set_pin_af(
            tx.pin_id(),
            tx.af(),
            false,
            config.tx_pull,
            gpio::OutputLevel::High,
        );
        gpio::set_pin_af(
            rx.pin_id(),
            rx.af(),
            true,
            config.rx_pull,
            gpio::OutputLevel::Keep,
        );

        lpuart_v4::configure(&T::regs(), &baud, config.parity, config.stop_bits);

        Ok(Self { peri, config, baud })
    }

    /// 拆分为发送/接收半部，可分别移动。
    pub fn split(self) -> (LpuartTx<'d, T>, LpuartRx<'d, T>) {
        let peri = self.peri;
        let config = self.config;
        (
            LpuartTx {
                peri: unsafe { peri.clone_unchecked() },
                config,
            },
            LpuartRx { peri, config },
        )
    }

    /// 实际生效的波特率（Hz）。
    ///
    /// 与 [`Config::baudrate`] 的差异来自 RM 15.3.4 的量化：
    /// `f_SCLK / (OVER × SCNT)` 中 `SCNT` 只能取整数值。
    pub fn baudrate(&self) -> u32 {
        self.baud.baudrate
    }

    /// 阻塞发送一个字节并等待本帧发送完成。
    ///
    /// 查询序列：等 `TXE` → 写 `SBUF` → 等 `TC` → 清 `TC`
    /// （RM 15.4.1 步骤 8~10）。
    pub fn blocking_write(&mut self, byte: u8) -> Result<(), Error> {
        let regs = T::regs();
        let mut timeout = PollTimeout::new(self.config.timeout, clocks().pclk.0);
        if !lpuart_v4::wait_txe(&regs, &mut timeout) {
            return Err(Error::Timeout);
        }
        lpuart_v4::write_data(&regs, byte);
        if !lpuart_v4::wait_tc(&regs, &mut timeout) {
            return Err(Error::Timeout);
        }
        lpuart_v4::clear_flags(&regs, lpuart_v4::FLAG_TC);
        Ok(())
    }

    /// 阻塞发送一批字节。
    pub fn blocking_write_all(&mut self, data: &[u8]) -> Result<(), Error> {
        for &byte in data {
            self.blocking_write(byte)?;
        }
        Ok(())
    }

    /// 阻塞接收一个字节。
    ///
    /// 查询序列：等 `RC` → 读 `SBUF` → 快照 `FE`/`PE` → 清 `RC` 与
    /// 错误标志 → 有错误则返回错误（RM 15.4.2 步骤 9~11）。
    pub fn blocking_read(&mut self) -> Result<u8, Error> {
        let regs = T::regs();
        let mut timeout = PollTimeout::new(self.config.timeout, clocks().pclk.0);
        if !lpuart_v4::wait_rc(&regs, &mut timeout) {
            return Err(Error::Timeout);
        }
        let byte = lpuart_v4::read_data(&regs);
        let isr = regs.isr().read();
        let fe = isr.fe();
        let pe = isr.pe();
        let mut flags = lpuart_v4::FLAG_RC;
        if fe {
            flags |= lpuart_v4::FLAG_FE;
        }
        if pe {
            flags |= lpuart_v4::FLAG_PE;
        }
        lpuart_v4::clear_flags(&regs, flags);
        if fe {
            return Err(Error::Frame);
        }
        if pe {
            return Err(Error::Parity);
        }
        Ok(byte)
    }

    /// 使能发送缓冲区空中断（`SCON.TXEIE`）。
    pub fn enable_tx_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_txeie(true));
    }

    /// 关闭发送缓冲区空中断（`SCON.TXEIE`）。
    pub fn disable_tx_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_txeie(false));
    }

    /// 使能接收完成中断（`SCON.RCIE`）。
    pub fn enable_rx_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_rcie(true));
    }

    /// 关闭接收完成中断（`SCON.RCIE`）。
    pub fn disable_rx_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_rcie(false));
    }

    /// 使能发送完成中断（`SCON.TCIE`）。
    ///
    /// 与 [`LpuartTx::enable_tx_complete_interrupt`] 的寄存器语义完全
    /// 相同（`SCON` 的普通 RW 位，RM 15.5.3）；未拆分句柄同样可以开关
    /// 这五位中断使能。
    pub fn enable_tx_complete_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_tcie(true));
    }

    /// 关闭发送完成中断（`SCON.TCIE`）。
    pub fn disable_tx_complete_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_tcie(false));
    }

    /// 使能帧错误中断（`SCON.FEIE`）。
    ///
    /// 与 [`LpuartRx::enable_frame_error_interrupt`] 的寄存器语义完全
    /// 相同（`SCON` 的普通 RW 位，RM 15.5.3）。
    pub fn enable_frame_error_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_feie(true));
    }

    /// 关闭帧错误中断（`SCON.FEIE`）。
    pub fn disable_frame_error_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_feie(false));
    }

    /// 使能奇偶校验错误中断（`SCON.PEIE`）。
    ///
    /// 与 [`LpuartRx::enable_parity_error_interrupt`] 的寄存器语义完全
    /// 相同（`SCON` 的普通 RW 位，RM 15.5.3）。
    pub fn enable_parity_error_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_peie(true));
    }

    /// 关闭奇偶校验错误中断（`SCON.PEIE`）。
    pub fn disable_parity_error_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_peie(false));
    }
}

impl<'d, T: Instance> LpuartTx<'d, T> {
    /// 阻塞发送一个字节并等待本帧发送完成。
    ///
    /// 查询序列：等 `TXE` → 写 `SBUF` → 等 `TC` → 清 `TC`
    /// （RM 15.4.1 步骤 8~10）。
    pub fn blocking_write(&mut self, byte: u8) -> Result<(), Error> {
        let regs = T::regs();
        let mut timeout = PollTimeout::new(self.config.timeout, clocks().pclk.0);
        if !lpuart_v4::wait_txe(&regs, &mut timeout) {
            return Err(Error::Timeout);
        }
        lpuart_v4::write_data(&regs, byte);
        if !lpuart_v4::wait_tc(&regs, &mut timeout) {
            return Err(Error::Timeout);
        }
        lpuart_v4::clear_flags(&regs, lpuart_v4::FLAG_TC);
        Ok(())
    }

    /// 阻塞发送一批字节。
    pub fn blocking_write_all(&mut self, data: &[u8]) -> Result<(), Error> {
        for &byte in data {
            self.blocking_write(byte)?;
        }
        Ok(())
    }

    /// 使能发送缓冲区空中断（`SCON.TXEIE`）。
    pub fn enable_tx_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_txeie(true));
    }

    /// 关闭发送缓冲区空中断（`SCON.TXEIE`）。
    pub fn disable_tx_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_txeie(false));
    }

    /// 使能发送完成中断（`SCON.TCIE`）。
    pub fn enable_tx_complete_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_tcie(true));
    }

    /// 关闭发送完成中断（`SCON.TCIE`）。
    pub fn disable_tx_complete_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_tcie(false));
    }
}

impl<'d, T: Instance> LpuartRx<'d, T> {
    /// 阻塞接收一个字节。
    ///
    /// 查询序列：等 `RC` → 读 `SBUF` → 快照 `FE`/`PE` → 清 `RC` 与
    /// 错误标志 → 有错误则返回错误（RM 15.4.2 步骤 9~11）。
    pub fn blocking_read(&mut self) -> Result<u8, Error> {
        let regs = T::regs();
        let mut timeout = PollTimeout::new(self.config.timeout, clocks().pclk.0);
        if !lpuart_v4::wait_rc(&regs, &mut timeout) {
            return Err(Error::Timeout);
        }
        let byte = lpuart_v4::read_data(&regs);
        let isr = regs.isr().read();
        let fe = isr.fe();
        let pe = isr.pe();
        let mut flags = lpuart_v4::FLAG_RC;
        if fe {
            flags |= lpuart_v4::FLAG_FE;
        }
        if pe {
            flags |= lpuart_v4::FLAG_PE;
        }
        lpuart_v4::clear_flags(&regs, flags);
        if fe {
            return Err(Error::Frame);
        }
        if pe {
            return Err(Error::Parity);
        }
        Ok(byte)
    }

    /// 使能接收完成中断（`SCON.RCIE`）。
    pub fn enable_rx_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_rcie(true));
    }

    /// 关闭接收完成中断（`SCON.RCIE`）。
    pub fn disable_rx_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_rcie(false));
    }

    /// 使能帧错误中断（`SCON.FEIE`）。
    pub fn enable_frame_error_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_feie(true));
    }

    /// 关闭帧错误中断（`SCON.FEIE`）。
    pub fn disable_frame_error_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_feie(false));
    }

    /// 使能奇偶校验错误中断（`SCON.PEIE`）。
    pub fn enable_parity_error_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_peie(true));
    }

    /// 关闭奇偶校验错误中断（`SCON.PEIE`）。
    pub fn disable_parity_error_interrupt(&mut self) {
        T::regs().scon().modify(|w| w.set_peie(false));
    }
}

// ---------------------------------------------------------------------------
// embedded-hal-nb 串口 trait
// ---------------------------------------------------------------------------

impl<'d, T: Instance> embedded_hal_nb::serial::ErrorType for LpuartTx<'d, T> {
    type Error = Error;
}

/// `nb::Write` 的实现为**阻塞语义**：LPUART 有 1 帧发送缓存，发送就绪
/// 由 `ISR.TXE` 判断，但本驱动的阻塞发送还要等本帧发送完成（`ISR.TC`）
/// 才返回，因此 `write()` 委托 `blocking_write` 而非返回 `WouldBlock`。
impl<'d, T: Instance> embedded_hal_nb::serial::Write<u8> for LpuartTx<'d, T> {
    fn write(&mut self, byte: u8) -> embedded_hal_nb::nb::Result<(), Error> {
        self.blocking_write(byte)?;
        Ok(())
    }

    fn flush(&mut self) -> embedded_hal_nb::nb::Result<(), Error> {
        // blocking_write 已等到 `TC`（发送完成），无需额外等待。
        Ok(())
    }
}

impl<'d, T: Instance> embedded_hal_nb::serial::ErrorType for LpuartRx<'d, T> {
    type Error = Error;
}

impl<'d, T: Instance> embedded_hal_nb::serial::Read<u8> for LpuartRx<'d, T> {
    fn read(&mut self) -> embedded_hal_nb::nb::Result<u8, Error> {
        let regs = T::regs();
        let isr = regs.isr().read();
        if isr.fe() {
            let _ = lpuart_v4::read_data(&regs);
            lpuart_v4::clear_flags(&regs, lpuart_v4::FLAG_RC | lpuart_v4::FLAG_FE);
            return Err(embedded_hal_nb::nb::Error::Other(Error::Frame));
        }
        if isr.pe() {
            let _ = lpuart_v4::read_data(&regs);
            lpuart_v4::clear_flags(&regs, lpuart_v4::FLAG_RC | lpuart_v4::FLAG_PE);
            return Err(embedded_hal_nb::nb::Error::Other(Error::Parity));
        }
        if !isr.rc() {
            return Err(embedded_hal_nb::nb::Error::WouldBlock);
        }
        let byte = lpuart_v4::read_data(&regs);
        lpuart_v4::clear_flags(&regs, lpuart_v4::FLAG_RC);
        Ok(byte)
    }
}

impl<'d, T: Instance> embedded_hal_nb::serial::ErrorType for Lpuart<'d, T> {
    type Error = Error;
}

impl<'d, T: Instance> embedded_hal_nb::serial::Write<u8> for Lpuart<'d, T> {
    fn write(&mut self, byte: u8) -> embedded_hal_nb::nb::Result<(), Error> {
        self.blocking_write(byte)?;
        Ok(())
    }

    fn flush(&mut self) -> embedded_hal_nb::nb::Result<(), Error> {
        Ok(())
    }
}

impl<'d, T: Instance> embedded_hal_nb::serial::Read<u8> for Lpuart<'d, T> {
    fn read(&mut self) -> embedded_hal_nb::nb::Result<u8, Error> {
        let regs = T::regs();
        let isr = regs.isr().read();
        if isr.fe() {
            let _ = lpuart_v4::read_data(&regs);
            lpuart_v4::clear_flags(&regs, lpuart_v4::FLAG_RC | lpuart_v4::FLAG_FE);
            return Err(embedded_hal_nb::nb::Error::Other(Error::Frame));
        }
        if isr.pe() {
            let _ = lpuart_v4::read_data(&regs);
            lpuart_v4::clear_flags(&regs, lpuart_v4::FLAG_RC | lpuart_v4::FLAG_PE);
            return Err(embedded_hal_nb::nb::Error::Other(Error::Parity));
        }
        if !isr.rc() {
            return Err(embedded_hal_nb::nb::Error::WouldBlock);
        }
        let byte = lpuart_v4::read_data(&regs);
        lpuart_v4::clear_flags(&regs, lpuart_v4::FLAG_RC);
        Ok(byte)
    }
}

// ---------------------------------------------------------------------------
// 实例与引脚单例
// ---------------------------------------------------------------------------

/// LPUART0 实例单例。
#[derive(Copy, Clone)]
pub struct Lpuart0 {
    _private: (),
}

/// LPUART1 实例单例。
#[derive(Copy, Clone)]
pub struct Lpuart1 {
    _private: (),
}

impl crate::peripheral::PeripheralType for Lpuart0 {}
impl crate::peripheral::PeripheralType for Lpuart1 {}

macro_rules! lpuart_peri_steal {
    ($t:ty) => {
        impl $t {
            /// 直接取得该实例，绕过 [`crate::init`] 的独占检查。
            ///
            /// # Safety
            ///
            /// 调用方须保证同一实例不被两处同时持有。
            pub unsafe fn steal() -> Peri<'static, Self> {
                unsafe { Peri::new_unchecked(Self { _private: () }) }
            }
        }
    };
}

lpuart_peri_steal!(Lpuart0);
lpuart_peri_steal!(Lpuart1);

impl Instance for Lpuart0 {
    fn regs() -> pac::lpuart_ddl_v4::Lpuart {
        pac::LPUART0
    }

    fn gate() -> PeripheralGate {
        PeripheralGate::Lpuart0
    }
}

impl Instance for Lpuart1 {
    fn regs() -> pac::lpuart_ddl_v4::Lpuart {
        pac::LPUART1
    }

    fn gate() -> PeripheralGate {
        PeripheralGate::Lpuart1
    }
}

/// 为单例引脚实现 LPUART 的引脚 trait。
///
/// 复用编号取自 DS Rev1.20 表 3-2 的端口复用表（与 RM 表 7-2、
/// SDK `driver/inc/gpio.h` 的 `GPIO_PAxx_AF_LPUART*_*` 宏一致）。
macro_rules! impl_pin_af {
    ($pin:ident, $trait:ident<$instance:ident> => $af:expr $(,)?) => {
        impl $trait<$instance> for $pin {
            fn af(&self) -> u8 {
                $af
            }
        }
    };
}

// 三种封装都引出的引脚。
use crate::peripherals::{PA00, PA02, PA03, PA09, PA10, PA11, PA12, PA13, PA14};
// 20 引脚封装（C8PB TSSOP20、C8UB QFN20）另外引出的引脚。
#[cfg(feature = "hc32l021-20pin")]
use crate::peripherals::{PA01, PA04, PA06, PA07, PA08, PA15};

// LPUART0：TX = PA04(AF1)/PA07(AF6)/PA11(AF5)/PA14(AF5)，
//          RX = PA03(AF1)/PA06(AF6)/PA10(AF5)/PA13(AF5)。
impl_pin_af!(PA11, TxPin<Lpuart0> => 5);
impl_pin_af!(PA14, TxPin<Lpuart0> => 5);
impl_pin_af!(PA03, RxPin<Lpuart0> => 1);
impl_pin_af!(PA10, RxPin<Lpuart0> => 5);
impl_pin_af!(PA13, RxPin<Lpuart0> => 5);

#[cfg(feature = "hc32l021-20pin")]
impl_pin_af!(PA04, TxPin<Lpuart0> => 1);
#[cfg(feature = "hc32l021-20pin")]
impl_pin_af!(PA07, TxPin<Lpuart0> => 6);
#[cfg(feature = "hc32l021-20pin")]
impl_pin_af!(PA06, RxPin<Lpuart0> => 6);

// LPUART1：TX = PA00(AF2)/PA01(AF1)/PA08(AF6)/PA15(AF5)，
//          RX = PA02(AF1)/PA09(AF6)/PA12(AF5)。
impl_pin_af!(PA00, TxPin<Lpuart1> => 2);
impl_pin_af!(PA02, RxPin<Lpuart1> => 1);
impl_pin_af!(PA09, RxPin<Lpuart1> => 6);
impl_pin_af!(PA12, RxPin<Lpuart1> => 5);

#[cfg(feature = "hc32l021-20pin")]
impl_pin_af!(PA01, TxPin<Lpuart1> => 1);
#[cfg(feature = "hc32l021-20pin")]
impl_pin_af!(PA08, TxPin<Lpuart1> => 6);
#[cfg(feature = "hc32l021-20pin")]
impl_pin_af!(PA15, TxPin<Lpuart1> => 5);

// ---------------------------------------------------------------------------
// 中断绑定
// ---------------------------------------------------------------------------

/// 在指定中断向量上绑定 LPUART0/1 中断处理骨架。
///
/// `$instance` 取实例单例的类型名（`Lpuart0` 或 `Lpuart1`），宏内部
/// 经 `$crate::lpuart::$instance` 定位，因此调用方无需先 `use` 该类型。
///
/// 生成的模块提供两个入口，**收发路径分开清除标志**：
///
/// - [`on_rx_interrupt`]：读 `ISR` 快照；`RC` 置位则读出 `SBUF`；
///   `FE`/`PE` 一并返回。**只清 `RC`/`FE`/`PE`**（`ICR` 单次写只清目标
///   位，其余位写 1——写 1 无效，RM 15.5.7）。
/// - [`on_tx_interrupt`]：**只清 `TC`**。
///
/// 分开清除的原因：`ISR.TC` 只能由软件经 `ICR.TCCF` 清除（RM 15.5.6/15.5.7），
/// 若接收路径顺手把 `TC` 一起清掉，同一向量上尚未上报的发送完成事件会
/// 被吞掉。
///
/// 关于帧错误：RM 15.3.5 只要求「检测到帧错误时 `LPUART_ISR.FE` 会被硬件
/// 置 1，用户程序应及时清除该标志」，**并未声明帧错误时接收的数据无效**。
/// 因此本骨架在 `FE` 置位时仍把 `SBUF` 的读出值返回，同时返回 `FE`
/// 标志，**由调用方决定是否丢弃该字节**。
///
/// 关于 `CTSIF`：本驱动**不实现硬件流控**（`SCON.CTSEN = 0`、
/// `SCON.CTSIE = 0`，见 `lpuart_v4::configure`），因此不会产生 CTS
/// 中断；RX 入口顺带清 `CTSIF` 只是为了避免该标志残留。**若后续接入
/// CTS 流控**（置 `SCON.CTSEN`/`SCON.CTSIE`），必须把 `CTSIF` 的清除
/// 从 RX 入口移出、交给 CTS 中断路径，否则 CTS 中断会被 RX 路径吞掉。
///
/// **骨架宏**：不使能任何中断使能位（`SCON` 的 `RCIE`/`TCIE`/`TXEIE`
/// 等保持 0 时 NVIC 不会收到该中断，RM 15.5.3），也不向用户交付
/// 字节——由调用方按需取用/丢弃并绑定向量。完整的中断驱动（回调通道、
/// 使能 API）待中断框架接入时补全。
///
/// # Safety
///
/// 宏生成的入口函数直接访问实例寄存器，调用方须保证 HAL 驱动唯一持有
/// 该外设；同一向量只能绑定一次。
///
/// 第一个参数是**生成模块的名字**，第二个参数是实例类型名（`Lpuart0`
/// 或 `Lpuart1`）。模块名须避开两个同名项：
///
/// - 实例类型名 `Lpuart0`/`Lpuart1`——模块与类型同在类型命名空间，
///   同名时报 E0255「the name is defined multiple times」；
/// - `#[interrupt]` 的向量处理函数名 `LPUART0`/`LPUART1`——虽然函数
///   与模块分属不同命名空间（不冲突），但同名会让调用点难以阅读。
///
/// 生成的是 `pub mod`，因此入口函数在定义模块之外可直接调用。
///
/// # Examples
///
/// ```ignore
/// use cortex_m_rt::interrupt;
/// // PAC 导出的中断枚举别名（类型命名空间）：`#[interrupt]` 展开后
/// // 用它核对向量确实存在。
/// use hc32_ddl_hal::pac::interrupt;
///
/// // 模块名避开实例类型名 `Lpuart0` 与向量处理函数名 `LPUART0`。
/// hc32_ddl_hal::bind_lpuart_v4_interrupt!(Lpuart0Irq, Lpuart0);
///
/// #[interrupt]
/// fn LPUART0() {
///     // safety: 该向量只绑定一次，驱动实例由应用独占。
///     let (byte, fe, pe) = unsafe { Lpuart0Irq::on_rx_interrupt() };
/// }
/// ```
#[macro_export]
macro_rules! bind_lpuart_v4_interrupt {
    ($irq:ident, $instance:ident) => {
        #[allow(non_snake_case)]
        pub mod $irq {
            /// 接收中断处理：返回 `(接收字节, 帧错误, 奇偶校验错误)`。
            ///
            /// 未发生的事件为 `(None, false, false)` 形态。帧错误时仍返回
            /// `SBUF` 的读出值，由调用方决定是否丢弃（RM 15.3.5 未声明
            /// 帧错误时接收数据无效）。
            ///
            /// 本入口只清 `RC`/`FE`/`PE`/`CTSIF`，**不碰 `TC`**（`TC` 由
            /// [`on_tx_interrupt`] 清）。`CTSIF` 的清除对本驱动无实际
            /// 作用（未实现 CTS 流控），仅避免标志残留；接入 CTS 流控
            /// 时须把 `CTSIF` 的清除移出本入口。
            #[allow(clippy::type_complexity)]
            pub unsafe fn on_rx_interrupt() -> (Option<u8>, bool, bool) {
                let regs = <$crate::lpuart::$instance as $crate::lpuart::Instance>::regs();
                let isr = regs.isr().read();
                let fe = isr.fe();
                let pe = isr.pe();
                let mut byte = None;
                if isr.rc() {
                    byte = Some(regs.sbuf().read().data());
                }
                // ICR 写 0 清除、写 1 无效：只清本次要清的位。
                // TCCF 写 1 = 不清 TC（TC 由 on_tx_interrupt 清）。
                regs.icr().write(|w| {
                    w.set_rccf(!isr.rc());
                    w.set_tccf(true);
                    w.set_fecf(!fe);
                    w.set_pecf(!pe);
                    w.set_ctsifcf(!isr.ctsif());
                });
                (byte, fe, pe)
            }

            /// 发送完成中断处理：返回 `true` 表示本帧已发送完成。
            ///
            /// 只清 `TC`（`ICR.TCCF`），不碰 `RC`/`FE`/`PE`。
            pub unsafe fn on_tx_interrupt() -> bool {
                let regs = <$crate::lpuart::$instance as $crate::lpuart::Instance>::regs();
                let tc = regs.isr().read().tc();
                regs.icr().write(|w| {
                    w.set_rccf(true);
                    w.set_tccf(!tc);
                    w.set_fecf(true);
                    w.set_pecf(true);
                    w.set_ctsifcf(true);
                });
                tc
            }
        }
    };
}
