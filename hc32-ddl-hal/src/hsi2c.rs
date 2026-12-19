//! HSI2C 驱动（HC32L021，`hsi2c/ddl_v1`）：主机在本模块，从机在
//! [`slave`]。
//!
//! HSI2C 是高速集成电路总线（I2C）模块，基地址 0x4000_BC00
//! （RM 17.5.1）。主机侧实现**阻塞轮询传输**，并实现 `embedded-hal` 1.0
//! 的 [`embedded_hal::i2c::I2c`]（7 位与 10 位地址、`write`/`read`/
//! `write_read`/`transaction`）。同一实例同一时刻只能由主机或从机之一
//! 持有：[`Hsi2c::new`] 关闭从机模式，[`slave::Hsi2cSlave::new`] 关闭
//! 主机模式。
//!
//! # 传输序列
//!
//! 命令缓冲区（`MTDR`）一次只容纳一条命令（3 位 `CMD` + 8 位 `DATA`），
//! 主机按下列序列推进（RM 17.3.3.1/17.3.3.2、17.4.1/17.4.2）：
//!
//! 1. 使能主机（`MCR.MEN = 1`）；主机在 `MCR.MEN = 0` 时不监视总线；
//! 2. 清主机标志（`MSCR` 写 1 清除）；
//! 3. 等 `MSR.BBF = 0`（总线空闲）；
//! 4. `MTDR.CMD = 0b100`（生成（重复）START 并发送地址字节）；
//! 5. 等 `MSR.TDF = 1`（发送缓冲区可写）后逐字节写数据
//!    （`CMD = 0b000`）；接收方向先写接收命令
//!    （`CMD = 0b001`，`DATA = 字节数 - 1`），再等 `MSR.RDF = 1` 从
//!    `MRDR` 取数；
//! 6. 相邻操作方向不同时，同一条 `CMD = 0b100` 命令即产生重复 START
//!    （RM 17.5.11 的命令语义就是「生成（重复）START」）；
//! 7. 结束写 `MTDR.CMD = 0b010`（STOP），等 `MSR.SDF = 1`；
//! 8. 按 RM 17.3.3.1「所有发送完成后，应关闭 I2C 主机使能」清
//!    `MCR.MEN`；下次事务开始时重新置位。
//!
//! 第 2 步（清标志）必须排在第 3 步（等总线空闲）**之前**：等待空闲
//! 的循环会顺带检查错误标志，若上一笔事务遗留的 `MSR.NDF`/`ALF`/`FEF`
//! 尚未清除，本次等待会立刻返回错误。
//!
//! 这与 `embedded-hal` 的 `transaction` 契约一致：首个操作前自动发
//! START，方向不同的相邻操作之间发重复 START，末尾自动发 STOP，末次
//! 接收的最后一个字节由主机 NACK（硬件自动完成，RM 17.3.3.1）。
//!
//! # 空缓冲读
//!
//! 长度为 0 的读操作仍然会产生地址阶段（`embedded-hal` 的 `read`
//! 契约是「ST SAD+R … NMAK SP」），但此时**没有**接收命令可下发。
//! RM 17.3.3.2 指出「I2C 主设备已启用且正忙，发送缓冲区为空，
//! `MCFGR1.AUTOSTOP` 被清除」会让主机把 SCL 持续拉低。因此本驱动在
//! 长度为 0 的读组之后补发一条「接收并丢弃 1 字节」命令
//! （`MTDR.CMD = 0b011`，`DATA = 0`，RM 17.5.11），使发送缓冲区始终有
//! 命令、主机对该字节发 NACK 后再发 STOP。**代价是该字节仍会从从机
//! 读出并被丢弃**。
//!
//! # 地址
//!
//! 7 位地址按 `embedded-hal` 约定右对齐（`0x00..=0x7F`），线上字节为
//! `(地址 << 1) | R/W`。
//!
//! 10 位地址按 I2C 标准（NXP UM10204 §3.1.11）的两字节编码发送：START
//! 命令携带头字节 `0b1111_0_A9_A8_R`（位 3 固定为 0，位 2:1 是地址的
//! 高 2 位 `A9:A8`，位 0 是 R/W），第二个字节（地址低 8 位）作为普通
//! 数据字节紧随其后。10 位读按标准序列先发一次写方向的地址阶段
//! （头字节 R/W = 0 + 地址低字节），再用重复 START 重发**读头字节**
//! （R/W = 1，不带地址低字节——从机已记住地址，随即转为发送方）。
//!
//! **RM 17.5.11 的主机命令字只有 8 位 `DATA` 字段，手册没有描述主机
//! 的 10 位地址序列，厂商 SDK 的主机接口（`HSI2C_MasterStart`）也只
//! 接受 8 位地址字节**，因此这里的 10 位编码是按 I2C 标准推出的实现，
//! 尚未上板验证，详见差异台账。
//!
//! # 引脚
//!
//! SCL/SDA 按 DS Rev1.20 表 3-2 的端口复用表选取可用引脚（`PINxx_SEL`
//! 的 AF 编号），并配为**开漏输出**：I2C 是线与总线，推挽输出会破坏
//! 线与语义（RM 17.3.2、SDK `GPIO_MD_OUTPUT_OD`）。上拉电阻外接，
//! 驱动默认不使能内部上拉。[`SclPin`]/[`SdaPin`] 与引脚复用表由主机、
//! 从机共用。
//!
//! # 不覆盖的范围
//!
//! - 中断驱动的主机状态机（`MIER` 与向量绑定）未实现，主机驱动为纯阻塞；
//! - 主机与从机同时运行（多主机）未实现；
//! - 高速模式（`MCCR1` 时序）未实现；
//! - 数据匹配（`MDMR`/`MCFGR1.MATCFG`）未实现；
//! - 总线空闲超时（`MCFGR2.BUSIDLE`）未启用。
//!
//! 从机侧未覆盖的范围见 [`slave`] 模块文档。

mod hsi2c_v1;
pub mod slave;

use core::time::Duration;

use embedded_hal::i2c::{
    ErrorKind, I2c, NoAcknowledgeSource, Operation, SevenBitAddress, TenBitAddress,
};

use crate::clock::{self, PeripheralGate, clocks};
use crate::gpio::{self, Pull};
use crate::pac;
use crate::peripheral::Peri;
use crate::time::PollTimeout;

use hsi2c_v1::Timing;

// ---------------------------------------------------------------------------
// 配置
// ---------------------------------------------------------------------------

/// HSI2C 主机配置。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Config {
    /// 目标 SCL 波特率（Hz）。
    ///
    /// 受 PCLK 与 RM 表 17-3 的时序下限约束：`PCLK / 4` 以上、或
    /// `CLKLO`/`SETHOLD`/`DATAVD` 达不到下限时构造失败
    /// （[`ConfigError::InvalidBaudrate`]）。常见取值 100 kHz（标准
    /// 模式）与 400 kHz（快速模式）。
    pub baudrate: u32,
    /// 单次等待（等 `TDF`/`RDF`/`SDF`/`BBF`）的超时上限。
    ///
    /// 超时按轮询次数估算（见 `crate::time` 的说明），不是精确墙钟
    /// 时间。默认值 100 ms 对 100 kHz 总线足够（一个字节约 90 µs）。
    pub timeout: Duration,
    /// SCL/SDA 的内部上拉。
    ///
    /// 默认 [`Pull::None`]：I2C 总线靠外部上拉电阻（RM 17.3.2）。
    /// 板级上拉不足时可改用 [`Pull::Up`]；本系列没有下拉寄存器，
    /// [`Pull::Down`] 会 panic。
    pub pull: Pull,
    /// 引脚低超时（`MCFGR3.PINLOW`）。
    ///
    /// 0（默认）表示**禁用**该功能（RM 17.5.8「当引脚低超时设置为零
    /// 时，引脚低超时功能被禁用」）：此时引脚持续低电平**不会**置
    /// `MSR.PLTF`，诊断完全由软件超时（[`Config::timeout`]）承担，
    /// 对应错误是 [`Error::Timeout`]。
    ///
    /// 非 0 时取值 1~4095（`MCFGR3.PINLOW` 为 12 位），同时置
    /// `MCFGR1.TIMECFG` 使 SCL 与 SDA 都纳入监视：引脚低电平持续超过
    /// `PINLOW × 256` 个**预分频器周期**、且期间没有引脚状态变化时置
    /// `MSR.PLTF`（RM 17.3.3.5），驱动返回 [`Error::PinLowTimeout`]。
    /// 一个预分频器周期 = `PCLK / 2^PRESCALE`（`PRESCALE` 见
    /// `MCFGR1.PRESCALE`），因此该超时对应
    /// `PINLOW × 256 × 2^PRESCALE` 个 PCLK 周期——RM 表 17-3 的注
    /// 明确「`FILTSCL`/`FILTSDA` 是唯一不乘 `2^PRESCALE` 的参数」，
    /// 其余时序参数都随预分频一起缩放。
    ///
    /// 取值指引：按「允许的最长合法低电平时间 ÷ (256 × 预分频器周期
    /// 长度)」反推并向上取整。例如 PCLK = 8 MHz、`PRESCALE = 0`
    /// （预分频器周期 125 ns）时，1 个 LSB = 256 × 125 ns = 32 µs；
    /// 若希望允许 100 µs 的合法低电平，取 `PINLOW = 4`
    /// （实际超时 128 µs）。取值过大则总线被从机拉低时不会及时报错，
    /// 取值过小则正常的长低电平（例如从机时钟拉伸）也会误报。
    pub pin_low: u16,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            baudrate: 100_000,
            timeout: Duration::from_millis(100),
            pull: Pull::None,
            pin_low: 0,
        }
    }
}

/// 构造期错误。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ConfigError {
    /// 当前 PCLK 下无法得到满足 RM 表 17-3 约束的时序参数。
    InvalidBaudrate,
    /// 引脚低超时取值超出 `MCFGR3.PINLOW` 的 12 位宽度。
    InvalidPinLow,
}

// ---------------------------------------------------------------------------
// 错误
// ---------------------------------------------------------------------------

/// 传输错误。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Error {
    /// 仲裁丢失或检测到非本主机产生的 START/STOP（`MSR.ALF`）。
    ArbitrationLost,
    /// 检测到 NACK（`MSR.NDF`）：地址阶段或数据阶段未被应答。
    ///
    /// 硬件的 `MSR.NDF` 不区分地址 NACK 与数据 NACK（RM 17.3.3.5 只说
    /// 「发送地址或数据时检测到 NACK」），厂商 SDK 的
    /// `HSI2C_MasterErrorGet` 同样只报「NACK」，因此这里统一按
    /// `embedded-hal` 的约定映射为
    /// [`NoAcknowledgeSource::Unknown`]。
    NoAcknowledge,
    /// 引脚低超时（`MSR.PLTF`）：SCL（或 SDA）长时间为低。
    ///
    /// 只有在 [`Config::pin_low`] 非 0（启用引脚低超时）时才可能出现。
    PinLowTimeout,
    /// 缓冲区错误（`MSR.FEF`）：没有先产生 START 就请求收发数据。
    Buffer,
    /// 等待超时。
    Timeout,
}

impl embedded_hal::i2c::Error for Error {
    fn kind(&self) -> ErrorKind {
        match self {
            Error::ArbitrationLost => ErrorKind::ArbitrationLoss,
            Error::NoAcknowledge => ErrorKind::NoAcknowledge(NoAcknowledgeSource::Unknown),
            // 引脚低超时与缓冲区错误都是总线状态异常，映射为 Bus。
            Error::PinLowTimeout | Error::Buffer => ErrorKind::Bus,
            Error::Timeout => ErrorKind::Other,
        }
    }
}

// ---------------------------------------------------------------------------
// 引脚
// ---------------------------------------------------------------------------

/// HSI2C 时钟线（SCL）引脚。
#[allow(private_bounds)]
pub trait SclPin: crate::gpio::Pin {
    /// `PINxx_SEL` 复用编号（AF1~AF7）。
    ///
    /// 取值来自 DS Rev1.20 表 3-2 的端口复用表（该表第一列表头写作
    /// `AF0`，实际对应引脚名，功能列自 `AF1` 起，与 RM 7.5.4.1 的
    /// `SEL` 编码 `0b001 = AF1` 一致，详见差异台账）。
    fn af(&self) -> u8;
}

/// HSI2C 数据线（SDA）引脚。
#[allow(private_bounds)]
pub trait SdaPin: crate::gpio::Pin {
    /// `PINxx_SEL` 复用编号（AF1~AF7）。
    fn af(&self) -> u8;
}

/// 打开 HSI2C 门控并把 SCL/SDA 切到开漏复用（主机与从机共用）。
fn init_bus(scl: &impl SclPin, sda: &impl SdaPin, pull: Pull) {
    // 门控：PERI_CLKEN0.HSI2C（RM 6.6.9），幂等。
    clock::enable_peripheral(PeripheralGate::Hsi2c, true);
    // 引脚复用：SCL/SDA 均为开漏输出（RM 17.3.2）。
    gpio::set_pin_af_open_drain(scl.pin_id(), scl.af(), pull);
    gpio::set_pin_af_open_drain(sda.pin_id(), sda.af(), pull);
}

/// 写 HSI2C 通信电平选择位（`GPIO_CTRL1.HSI2C_LSEL`，RM 7.3.8）。
///
/// 该位位于 GPIOAUX（`gpioaux/ddl_v1_3`）的 `CTRL1`，与 GPIOA 同基址、
/// 共用 `PERI_CLKEN0.GPIO` 门控；仅在 GPIOAUX 后端已适配时提供。
#[cfg(all(gpioaux_ddl_v1_3, peri_gpioaux))]
fn set_hsi2c_lsel(enable: bool) {
    cortex_m::interrupt::free(|_| pac::GPIOAUX.ctrl1().modify(|w| w.set_hsi2c_lsel(enable)));
}

// ---------------------------------------------------------------------------
// 实例
// ---------------------------------------------------------------------------

/// HSI2C 实例单例。
#[derive(Copy, Clone)]
pub struct Hsi2cPeri {
    _private: (),
}

impl crate::peripheral::PeripheralType for Hsi2cPeri {}

impl Hsi2cPeri {
    /// 直接取得该实例，绕过 [`crate::init`] 的独占检查。
    ///
    /// # Safety
    ///
    /// 调用方须保证同一实例不被两处同时持有。
    pub unsafe fn steal() -> Peri<'static, Self> {
        unsafe { Peri::new_unchecked(Self { _private: () }) }
    }
}

// ---------------------------------------------------------------------------
// 驱动
// ---------------------------------------------------------------------------

/// HSI2C 主机驱动（阻塞轮询）。
pub struct Hsi2c<'d> {
    /// 持有实例单例维持独占；寄存器访问经 PAC 全局常量。
    #[allow(dead_code)]
    peri: Peri<'d, Hsi2cPeri>,
    config: Config,
    /// 时序参数：错误恢复时复位主机后需要重新下发。
    timing: Timing,
}

impl<'d> Hsi2c<'d> {
    /// 接管实例并配置为 I2C 主机（含引脚复用与时序参数）。
    ///
    /// 步骤（RM 17.4.1）：使能 `PERI_CLKEN0.HSI2C` → 配置 SCL/SDA 为
    /// 开漏复用 → 关闭从机模式（含从机中断）→ 软件复位主机 → 下发时序
    /// 寄存器。
    ///
    /// 主机使能（`MCR.MEN`）在**每次事务开始时**才置位、结束时按
    /// RM 17.3.3.1 清除，因此构造完成时主机仍处于禁用状态（此时才允许
    /// 修改 `MCFGR1`/`MCFGR2`/`MCFGR3`/`MCCR0`，RM 17.5.6~17.5.9）。
    ///
    /// # Errors
    ///
    /// 当前 PCLK 下无法得到满足 RM 表 17-3 约束的时序参数时返回
    /// [`ConfigError::InvalidBaudrate`]；[`Config::pin_low`] 超出
    /// `MCFGR3.PINLOW` 的 12 位宽度时返回 [`ConfigError::InvalidPinLow`]。
    pub fn new(
        peri: Peri<'d, Hsi2cPeri>,
        scl: Peri<'d, impl SclPin>,
        sda: Peri<'d, impl SdaPin>,
        config: Config,
    ) -> Result<Self, ConfigError> {
        // 先算时序，失败时不动硬件。
        let pclk = clocks().pclk.0;
        let timing =
            hsi2c_v1::compute_timing(pclk, config.baudrate).ok_or(ConfigError::InvalidBaudrate)?;
        if config.pin_low > 0x0FFF {
            return Err(ConfigError::InvalidPinLow);
        }

        init_bus(&*scl, &*sda, config.pull);

        let regs = pac::HSI2C;
        // 从机禁用：与 SDK `HSI2C_MasterInit` 的「Master enable, slave
        // disable」一致，避免先前经 `steal()` 启用的从机逻辑在主机传输
        // 期间应答地址；同时关闭全部从机中断，防止遗留标志继续触发
        // HSI2C 中断（`SCR0.RST`/关 `SEN` 是否清除 `SIER`，手册未说明）。
        hsi2c_v1::disable_slave(&regs);
        hsi2c_v1::reset_slave_interrupts(&regs);
        // 复位主机：复位会清掉除 MCR 外的全部主机寄存器（RM 17.5.2），
        // 因此复位后再下发时序。主机此时为禁用状态（`MCR.MEN = 0`），
        // 配置寄存器可写。
        hsi2c_v1::reset_master(&regs);
        hsi2c_v1::apply_config(&regs, &timing, config.pin_low);
        hsi2c_v1::clear_all_flags(&regs);

        Ok(Self {
            peri,
            config,
            timing,
        })
    }

    /// 实际生效的 SCL 频率（Hz）。
    ///
    /// 与 [`Config::baudrate`] 的差异来自 RM 表 17-1 的量化：SCL 周期
    /// 只能取 `CLKHI + CLKLO + 2 + SCL_LATENCY` 的整数倍。
    pub fn baudrate(&self) -> u32 {
        self.timing.baudrate
    }

    /// 使能或关闭 HSI2C 通信电平选择（`GPIO_CTRL1.HSI2C_LSEL`）。
    ///
    /// RM 7.3.8：该位用于**低电压电平识别**，且**仅当 PA02 与 PA11 选择
    /// HSI2C 功能时**生效；按 RM 的表述，置 1 时 **HSI2C 与 GPIO** 的
    /// 输入都按低电压电平识别，置 0 时为正常电平识别。
    ///
    /// **与 DS 的表述冲突**：DS Rev1.20 表 5-22「PA02/PA11 低电压电平
    /// 识别特性」的注 2 写「该电平识别特性仅用于 I2C 通信，与 GPIO 端口
    /// 输入特性无关」（该表给出 `V_IH ≥ 0.7 × V_CAP`、
    /// `V_IL ≤ 0.3 × V_CAP`）。RM 与 DS 说法不一致，详见差异台账；本
    /// 函数按 RM 7.3.8 的字面语义实现（该位同时影响 GPIO 输入识别）。
    ///
    /// 该位位于 GPIOAUX（`gpioaux/ddl_v1_3`）的 `CTRL1`，与 GPIOA 同
    /// 基址、共用 `PERI_CLKEN0.GPIO` 门控；本函数仅在 GPIOAUX 后端已
    /// 适配时提供。从机侧的同一开关是
    /// [`slave::Hsi2cSlave::set_low_voltage_level`]。
    #[cfg(all(gpioaux_ddl_v1_3, peri_gpioaux))]
    pub fn set_low_voltage_level(&mut self, enable: bool) {
        set_hsi2c_lsel(enable);
    }

    /// 单次等待的超时预算。
    fn timeout(&self) -> PollTimeout {
        PollTimeout::new(self.config.timeout, clocks().pclk.0)
    }

    /// 主机复位并重新下发配置（错误恢复用）。
    ///
    /// RM 17.3.3.5 要求软件响应 `ALF`/`PLTF` 时用 `MCR.RST` 终止当前
    /// 命令；复位会清掉除 `MCR` 外的全部主机寄存器，因此复位后必须
    /// 重新下发时序（厂商 SDK 只写 `MCR` 未重新配置，复位后时序寄存器
    /// 已回到复位值）。恢复后主机保持禁用，下次事务开始时再置位
    /// `MCR.MEN`。
    fn recover(&self) {
        let regs = pac::HSI2C;
        hsi2c_v1::reset_master(&regs);
        hsi2c_v1::apply_config(&regs, &self.timing, self.config.pin_low);
        hsi2c_v1::clear_all_flags(&regs);
    }

    /// 检查状态寄存器中的错误标志。
    fn check_error(&self, status: &pac::hsi2c_ddl_v1::regs::Msr) -> Option<Error> {
        if status.alf() {
            Some(Error::ArbitrationLost)
        } else if status.ndf() {
            Some(Error::NoAcknowledge)
        } else if status.fef() {
            Some(Error::Buffer)
        } else if status.pltf() {
            Some(Error::PinLowTimeout)
        } else {
            None
        }
    }

    /// 等 `MSR.TDF = 1`（发送缓冲区可写）。
    fn wait_tdf(&self) -> Result<(), Error> {
        let regs = pac::HSI2C;
        let mut timeout = self.timeout();
        loop {
            let status = hsi2c_v1::read_status(&regs);
            if let Some(err) = self.check_error(&status) {
                return Err(err);
            }
            if status.tdf() {
                return Ok(());
            }
            if !timeout.tick() {
                return Err(Error::Timeout);
            }
        }
    }

    /// 等 `MSR.RDF = 1`（接收缓冲区有数据）。
    fn wait_rdf(&self) -> Result<(), Error> {
        let regs = pac::HSI2C;
        let mut timeout = self.timeout();
        loop {
            let status = hsi2c_v1::read_status(&regs);
            if let Some(err) = self.check_error(&status) {
                return Err(err);
            }
            if status.rdf() {
                return Ok(());
            }
            if !timeout.tick() {
                return Err(Error::Timeout);
            }
        }
    }

    /// 等 `MSR.SDF = 1`（STOP 条件已发出）。
    fn wait_sdf(&self) -> Result<(), Error> {
        let regs = pac::HSI2C;
        let mut timeout = self.timeout();
        loop {
            let status = hsi2c_v1::read_status(&regs);
            if let Some(err) = self.check_error(&status) {
                return Err(err);
            }
            if status.sdf() {
                return Ok(());
            }
            if !timeout.tick() {
                return Err(Error::Timeout);
            }
        }
    }

    /// 等总线空闲（`MSR.BBF = 0`）。
    fn wait_bus_idle(&self) -> Result<(), Error> {
        let regs = pac::HSI2C;
        let mut timeout = self.timeout();
        loop {
            let status = hsi2c_v1::read_status(&regs);
            if let Some(err) = self.check_error(&status) {
                return Err(err);
            }
            if !status.bbf() {
                return Ok(());
            }
            if !timeout.tick() {
                return Err(Error::Timeout);
            }
        }
    }

    /// 发一次地址阶段。
    ///
    /// `MTDR.CMD = 0b100` 的语义就是「生成（重复）START 并发送地址」
    /// （RM 17.5.11）：主机空闲时产生 START，传输进行中则产生重复
    /// START，因此首次地址与方向切换处的地址用同一条命令。
    ///
    /// 7 位地址的地址字节由 `read` 决定 R/W 位；10 位地址的头字节是
    /// `0b1111_0_A9_A8_R`（R/W 在最低位）。
    ///
    /// **地址低字节只在写方向的地址阶段发出**：写方向要先把完整的
    /// 10 位地址告诉从机（头字节 + 低字节）；读方向的重复 START 之后
    /// 只发读头字节，从机已记住地址，随即转为发送方（I2C 标准
    /// UM10204 §3.1.11 图 15：重复 START 后只有 `11110XX1` 一个字节）。
    /// 若读方向仍发低字节，该字节会被当作主机发出的第一个数据字节，
    /// 与从机的发送方向冲突。
    fn send_address(&self, addr: &AddressBytes, read: bool) -> Result<(), Error> {
        self.wait_tdf()?;
        hsi2c_v1::write_command(&pac::HSI2C, hsi2c_v1::CMD_START_TX, addr.start_byte(read));
        if !read && let Some(second) = addr.follow_byte() {
            self.wait_tdf()?;
            hsi2c_v1::write_command(&pac::HSI2C, hsi2c_v1::CMD_TX_DATA, second);
        }
        Ok(())
    }

    /// 写一批数据字节。
    fn write_bytes(&self, data: &[u8]) -> Result<(), Error> {
        for &byte in data {
            self.wait_tdf()?;
            hsi2c_v1::write_command(&pac::HSI2C, hsi2c_v1::CMD_TX_DATA, byte);
        }
        Ok(())
    }

    /// 接收一组连续读操作的数据。
    ///
    /// `operations[start..end]` 全部是读操作，总长 `total` 字节。整组
    /// 用**同一条接收命令流**覆盖（相邻同类型操作之间不产生 SP/SR，
    /// `embedded-hal` 的 `transaction` 契约），收到的字节按组内顺序
    /// 依次写入各缓冲。
    ///
    /// 接收命令一次最多 256 字节（`MTDR.DATA = 字节数 - 1`，RM
    /// 17.5.11），超过时按 256 字节一段下发多条接收命令。RM 17.3.3.1
    /// 规定「缓冲区中的下一个命令也是接收数据命令」时主机才对最后一个
    /// 字节发 NACK，因此下一段的接收命令要在本段最后一个字节被取走
    /// **之前**排进发送缓冲区，否则主机会在段边界误发 NACK。
    fn read_group(
        &self,
        operations: &mut [Operation<'_>],
        start: usize,
        end: usize,
        total: usize,
    ) -> Result<(), Error> {
        let regs = pac::HSI2C;
        let mut received = 0usize;
        // 当前接收命令还剩多少字节未到达。
        let mut current_left = 0usize;
        // 已排进发送缓冲区、但还没开始到达的下一条接收命令的字节数。
        let mut queued = 0usize;
        // 组内下一个要写入的缓冲下标与该缓冲内的偏移。
        let mut cursor = start;
        let mut buf_off = 0usize;

        while received < total {
            if current_left == 0 {
                if queued > 0 {
                    // 上一轮提前排入的接收命令开始生效。
                    current_left = queued;
                    queued = 0;
                } else {
                    let chunk = core::cmp::min(total - received, 256);
                    self.wait_tdf()?;
                    hsi2c_v1::write_command(&regs, hsi2c_v1::CMD_RX_DATA, (chunk - 1) as u8);
                    current_left = chunk;
                }
            }
            // 当前接收命令只剩最后一个字节、且后面还有数据时，先把下一条
            // 接收命令排进发送缓冲区，避免主机在段边界发 NACK。
            if current_left == 1 && received + 1 < total && queued == 0 {
                let next = core::cmp::min(total - received - 1, 256);
                self.wait_tdf()?;
                hsi2c_v1::write_command(&regs, hsi2c_v1::CMD_RX_DATA, (next - 1) as u8);
                queued = next;
            }
            self.wait_rdf()?;
            let byte = match hsi2c_v1::read_rx_data(&regs) {
                Some(byte) => byte,
                None => return Err(Error::Buffer),
            };
            // 把字节写入组内下一个还没写满的缓冲。
            loop {
                if cursor >= end {
                    break;
                }
                if let Operation::Read(buf) = &mut operations[cursor]
                    && buf_off < buf.len()
                {
                    buf[buf_off] = byte;
                    buf_off += 1;
                    break;
                }
                cursor += 1;
                buf_off = 0;
            }
            received += 1;
            current_left -= 1;
        }
        Ok(())
    }

    /// 发 STOP 并等 `SDF`。
    fn send_stop(&self) -> Result<(), Error> {
        self.wait_tdf()?;
        hsi2c_v1::write_command(&pac::HSI2C, hsi2c_v1::CMD_STOP, 0);
        self.wait_sdf()
    }

    /// 执行一次事务；出错时复位主机并重新下发配置。
    fn run_transaction(
        &mut self,
        addr: AddressBytes,
        operations: &mut [Operation<'_>],
    ) -> Result<(), Error> {
        let result = self.run_transaction_inner(addr, operations);
        if result.is_err() {
            // RM 17.3.3.5：错误标志在清除前会阻止新的 START，且 ALF/PLTF
            // 要求软件用 MCR.RST 终止当前命令。
            self.recover();
        }
        result
    }

    /// 事务主体。
    fn run_transaction_inner(
        &mut self,
        addr: AddressBytes,
        operations: &mut [Operation<'_>],
    ) -> Result<(), Error> {
        if operations.is_empty() {
            // 空事务不产生任何总线动作。
            return Ok(());
        }
        let regs = pac::HSI2C;
        // 使能主机：主机在 `MCR.MEN = 0` 时不监视总线（BBF 不更新），
        // 因此必须先置位再等总线空闲。事务结束时按 RM 17.3.3.1 清除。
        hsi2c_v1::enable_master(&regs);
        // 先清上一轮遗留的标志，再判断总线是否空闲：否则上一轮的错误
        // 标志会让本次的空闲等待直接返回错误。
        hsi2c_v1::clear_all_flags(&regs);
        self.wait_bus_idle()?;

        // 10 位地址的读操作需要先发一次写方向的地址阶段（START + 两
        // 个地址字节），再用重复 START 重发地址；7 位地址不需要。
        let ten_bit = matches!(addr, AddressBytes::Ten(_));
        // 上一个操作的方向：`Some(true)` = 写、`Some(false)` = 读、
        // `None` = 还没有操作。相邻同类型操作之间不产生 SP/SR，因此
        // 只有方向变化（或首个操作）时才发新的地址阶段
        // （`embedded-hal` 的 `transaction` 契约）。
        let mut prev_write: Option<bool> = None;
        let mut index = 0usize;

        while index < operations.len() {
            match &mut operations[index] {
                Operation::Write(buf) => {
                    if prev_write != Some(true) {
                        self.send_address(&addr, false)?;
                    }
                    self.write_bytes(buf)?;
                    index += 1;
                    // 合并后续连续写操作：不发新的地址阶段，数据直接
                    // 跟在同一次传输里。
                    while index < operations.len() {
                        let Operation::Write(next) = &mut operations[index] else {
                            break;
                        };
                        self.write_bytes(next)?;
                        index += 1;
                    }
                    prev_write = Some(true);
                }
                Operation::Read(_) => {
                    // 收集连续读操作为一组，整组用同一条接收命令流。
                    let group_start = index;
                    let mut total = 0usize;
                    let mut end = index;
                    while end < operations.len() {
                        let Operation::Read(buf) = &operations[end] else {
                            break;
                        };
                        total += buf.len();
                        end += 1;
                    }
                    if prev_write != Some(false) {
                        if ten_bit && prev_write.is_none() {
                            // 10 位读的起始：先按写方向发一次完整地址
                            // （头字节 R/W = 0），再用重复 START 重发读
                            // 方向的地址（头字节 R/W = 1）。两段地址都
                            // 期望从机 ACK（I2C 标准 UM10204 §3.1.11
                            // 图 15：A1 与 A3 均为 ACK）。
                            self.send_address(&addr, false)?;
                        }
                        self.send_address(&addr, true)?;
                    }
                    if total == 0 {
                        // 空读组：没有接收命令可下发，发送缓冲区会变空
                        // 而主机仍处于忙状态，RM 17.3.3.2 指出这种状态
                        // 会把 SCL 持续拉低。补一条「接收并丢弃 1 字节」
                        // 命令（`CMD = 0b011`），使主机对该字节发 NACK
                        // 后再发 STOP。
                        self.wait_tdf()?;
                        hsi2c_v1::write_command(&regs, hsi2c_v1::CMD_RX_DISCARD, 0);
                    } else {
                        self.read_group(operations, group_start, end, total)?;
                    }
                    index = end;
                    prev_write = Some(false);
                }
            }
        }

        self.send_stop()?;
        // RM 17.3.3.1：「所有发送完成后，应关闭 I2C 主机使能」。
        hsi2c_v1::disable_master(&regs);
        Ok(())
    }
}

/// 地址阶段的字节序列。
#[derive(Copy, Clone, Debug)]
enum AddressBytes {
    /// 7 位地址（`embedded-hal` 约定右对齐）。
    Seven(u8),
    /// 10 位地址。
    Ten(u16),
}

impl AddressBytes {
    /// START 命令携带的地址字节。
    ///
    /// 7 位地址：`((地址 & 0x7F) << 1) | R/W`。
    ///
    /// 10 位地址的头字节按 I2C 标准（NXP UM10204 §3.1.11）为
    /// `0b1111_0_A9_A8_R`——位 3 固定 0，位 2:1 是地址的高 2 位
    /// `A9:A8`，位 0 是 R/W。例如地址 `0x2AA`（`A9:A8 = 0b10`）的写
    /// 头字节是 `0xF4`、读头字节是 `0xF5`。
    fn start_byte(&self, read: bool) -> u8 {
        match self {
            AddressBytes::Seven(addr) => (addr << 1) | u8::from(read),
            AddressBytes::Ten(addr) => 0xF0 | ((((*addr >> 8) as u8) & 0x03) << 1) | u8::from(read),
        }
    }

    /// START 之后作为普通数据字节发送的地址字节（仅 10 位地址有）。
    fn follow_byte(&self) -> Option<u8> {
        match self {
            AddressBytes::Seven(_) => None,
            AddressBytes::Ten(addr) => Some((*addr & 0xFF) as u8),
        }
    }
}

// ---------------------------------------------------------------------------
// embedded-hal
// ---------------------------------------------------------------------------

impl embedded_hal::i2c::ErrorType for Hsi2c<'_> {
    type Error = Error;
}

impl I2c<SevenBitAddress> for Hsi2c<'_> {
    fn transaction(
        &mut self,
        address: SevenBitAddress,
        operations: &mut [Operation<'_>],
    ) -> Result<(), Self::Error> {
        self.run_transaction(AddressBytes::Seven(address), operations)
    }
}

impl I2c<TenBitAddress> for Hsi2c<'_> {
    fn transaction(
        &mut self,
        address: TenBitAddress,
        operations: &mut [Operation<'_>],
    ) -> Result<(), Self::Error> {
        self.run_transaction(AddressBytes::Ten(address), operations)
    }
}

// ---------------------------------------------------------------------------
// 引脚复用表
// ---------------------------------------------------------------------------

// PA02（SDA/AF7）、PA03（SDA/AF2）、PA10（SDA/AF6）与 PA11（SCL/AF6）
// 在三种封装上都引出（DS Rev1.20 第 3 章引脚表）。
use crate::peripherals::{PA02, PA03, PA10, PA11};
// 20 引脚封装（C8PB TSSOP20、C8UB QFN20）另外引出 PA01/PA04/PA06/PA07。
#[cfg(feature = "hc32l021-20pin")]
use crate::peripherals::{PA01, PA04, PA06, PA07};

/// 为单例引脚实现 HSI2C 的引脚 trait。
///
/// 复用编号取自 DS Rev1.20 表 3-2 的端口复用表（与 RM 表 7-2、
/// SDK `driver/inc/gpio.h` 的 `GPIO_PAxx_AF_HSI2C_*` 宏一致）。
macro_rules! impl_pin_af {
    ($pin:ident, $trait:ident => $af:expr $(,)?) => {
        impl $trait for $pin {
            fn af(&self) -> u8 {
                $af
            }
        }
    };
}

impl_pin_af!(PA11, SclPin => 6);
impl_pin_af!(PA02, SdaPin => 7);
impl_pin_af!(PA03, SdaPin => 2);
impl_pin_af!(PA10, SdaPin => 6);

#[cfg(feature = "hc32l021-20pin")]
impl_pin_af!(PA01, SclPin => 7);
#[cfg(feature = "hc32l021-20pin")]
impl_pin_af!(PA04, SclPin => 2);
#[cfg(feature = "hc32l021-20pin")]
impl_pin_af!(PA07, SclPin => 1);
#[cfg(feature = "hc32l021-20pin")]
impl_pin_af!(PA06, SdaPin => 1);
