//! 循环冗余校验（CRC）。
//!
//! 本外设只有三个寄存器：控制/标志、结果与数据入口（各版本 RM 寄存器
//! 列表）。算法执行标准 ISO/IEC 13239；工作模式分**编码模式**（写入原始
//! 数据，读出 CRC 值）与**校验模式**（继续写入 CRC 校验值，读校验标志），
//! 写入位宽支持 8/16/32 位，须遵循「位宽一致、先低后高」：每次写入的
//! 数据用与其有效位宽相等的写操作，同一逻辑值拆分写入时低位在前。同一
//! 份字节序列按 8/16/32 位三种喂法结果相同（RM 写入位宽小节示例）。
//!
//! 两种寄存器布局按后端 cfg 选择（AGENTS.md「HAL 源码布局与命名」），
//! 公开路径保持一致：
//!
//! - HC32L110（`crc_ddl_v1`，基址 0x4002_0900，RM 20 章）：固定
//!   CRC-16/CCITT-FALSE（x¹⁶+x¹²+x⁵+1，初值 0xFFFF，RM 20.2/20.4.1），
//!   校验标志为 RESULT.FLAG（位 16）。`Crc::steal` 构造，
//!   [`init`] 无参数。
//! - HC32L13x（`crc_ddl_v2_1`，基址 0x4002_0900，RM 23 章）：经
//!   [`Algorithm`] 选择 CRC-16（初值 0xFFFF）或 CRC-32（初值
//!   0xFFFF_FFFF，RM 23.4.1~23.4.4），多项式分别为 x¹⁶+x¹²+x⁵+1 与
//!   x³²+x²⁶+x²³+x²²+x¹⁶+x¹²+x¹¹+x¹⁰+x⁸+x⁷+x⁵+x⁴+x²+x+1（RM 23.2）；
//!   校验标志为 CR.FLAG（位 1）。`Crc::new` 接收 [`crate::Peripherals`]
//!   的 `CRC` 单例，[`init`] 带 [`Algorithm`] 参数。
//!
//! 校验模式向 CRC_DATA 追加校验值后由硬件置位标志，比较机制与生效时刻
//! 各版本 RM 均未说明（手册未说明）：追加宽度按算法位宽、与数据写入位宽
//! 无关（低字节/低半字在前，与 SDK `CRCx_Check*` 实现一致）；该等价性
//! 属手册外推断，列为板测首验项。
//!
//! ## FLAG 判定机制（手册未说明，待板测）
//!
//! RM 只定义标志位的 0/1 含义，比较机制与生效时刻未说明。候选机制：
//! 内部残差与固定常数比较，或与最后一次写入值比较。本驱动的校验序列
//! （数据 → 按算法位宽追加校验值 → 读标志）与 RM 编码/校验模式的步序
//! 一致；板测若判定需改用其他追加方式，修订各后端的 `append_crc` 后
//! 交回审阅复核。

use crate::clock::{PeripheralGate, enable_peripheral};
use crate::pac;

#[cfg(crc_ddl_v1)]
mod crc_v1;
#[cfg(crc_ddl_v2_1)]
mod crc_v2_1;

// ---------------------------------------------------------------------------
// HC32L110（crc/ddl_v1，固定 CRC-16）
// ---------------------------------------------------------------------------

/// CRC-16 驱动（HC32L110）。
///
/// 单例外设，经 [`Crc::steal`] 取得；门控（PERI_CLKEN.CRC，RM 3.5.8 位
/// 26）在构造时开启。PERI_RESET 位 26（RM 4.2.2，R/W）复位默认为 1
/// （正常工作），本驱动不操作该位；若他处将其清 0，模块将处于复位状态，
/// 须重新置 1 方可使用。
#[cfg(crc_ddl_v1)]
pub struct Crc {
    _private: (),
}

#[cfg(crc_ddl_v1)]
impl Crc {
    /// 取得 CRC 驱动并开启其门控。
    ///
    /// # Safety
    ///
    /// 单例外设，调用方须保证全程序只有一份实例在用。
    pub unsafe fn steal() -> Self {
        enable_peripheral(PeripheralGate::Crc, true);
        Self { _private: () }
    }

    /// 初始化 CRC 计算（向 RESULT 写 0xFFFF，RM 20.4.1/20.4.2 Step1）。
    ///
    /// 每次新计算前必须调用；写入后内部计算值回到初值 0xFFFF。
    pub fn init(&mut self) {
        crc_v1::init();
    }

    /// 读取当前 CRC 计算结果（RESULT.RESULT，RM 20.5.2）。
    ///
    /// 编码模式下即本次序列的 CRC 值。
    pub fn result(&self) -> u16 {
        crc_v1::result()
    }

    /// 编码模式一步完成（8 位字节序列）：init → 喂数据 → 返回 CRC 值。
    ///
    /// 等价于依次调用 [`Crc::init`]、[`Crc::feed_bytes`]、[`Crc::result`]。
    /// 空切片返回初值 0xFFFF。
    pub fn compute_bytes(&mut self, data: &[u8]) -> u16 {
        self.init();
        self.feed_bytes(data);
        self.result()
    }

    /// 编码模式一步完成（16 位半字序列）。
    ///
    /// 与 [`Crc::compute_bytes`] 接受按小端序列化后的同一字节序列等价
    /// （RM 20.3.3）。
    pub fn compute_u16(&mut self, data: &[u16]) -> u16 {
        self.init();
        self.feed_u16(data);
        self.result()
    }

    /// 编码模式一步完成（32 位字序列）。
    ///
    /// 与 [`Crc::compute_bytes`] 接受按小端序列化后的同一字节序列等价
    /// （RM 20.3.3）。
    pub fn compute_u32(&mut self, data: &[u32]) -> u16 {
        self.init();
        self.feed_u32(data);
        self.result()
    }

    /// 校验模式一步完成（8 位字节序列）：init → 喂数据 → 追加 `crc` →
    /// 返回 FLAG。
    ///
    /// 校验输入为「原始数据 + CRC 校验值」（RM 20.3.1），追加的校验值按
    /// 一次 16 位写输入（位序说明见模块级 FLAG 一节）。返回 `true` 表示
    /// `RESULT.FLAG = 1`（校验正确）。
    pub fn check_bytes(&mut self, data: &[u8], crc: u16) -> bool {
        self.init();
        self.feed_bytes(data);
        crc_v1::append_crc16(crc);
        crc_v1::flag()
    }

    /// 校验模式一步完成（16 位半字序列）。
    pub fn check_u16(&mut self, data: &[u16], crc: u16) -> bool {
        self.init();
        self.feed_u16(data);
        crc_v1::append_crc16(crc);
        crc_v1::flag()
    }

    /// 校验模式一步完成（32 位字序列）。
    pub fn check_u32(&mut self, data: &[u32], crc: u16) -> bool {
        self.init();
        self.feed_u32(data);
        crc_v1::append_crc16(crc);
        crc_v1::flag()
    }
}

// ---------------------------------------------------------------------------
// HC32L13x（crc/ddl_v2_1，CRC-16/CRC-32 可选）
// ---------------------------------------------------------------------------

/// CRC 编码方式（CR.CR，RM 23.5.2 位 0）。
#[cfg(crc_ddl_v2_1)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Algorithm {
    /// CRC-16，多项式 x¹⁶+x¹²+x⁵+1，初值 0xFFFF（RM 23.4.1/23.4.2）。
    Crc16,
    /// CRC-32，多项式 x³²+x²⁶+x²³+x²²+x¹⁶+x¹²+x¹¹+x¹⁰+x⁸+x⁷+x⁵+x⁴+x²+x+1，
    /// 初值 0xFFFF_FFFF（RM 23.4.3/23.4.4）。
    Crc32,
}

#[cfg(crc_ddl_v2_1)]
impl Algorithm {
    /// CR.CR 编码。
    const fn encode(self) -> bool {
        match self {
            Algorithm::Crc16 => false,
            Algorithm::Crc32 => true,
        }
    }

    /// 结果寄存器写入的初值（RM 23.5.3）。
    const fn init_value(self) -> u32 {
        match self {
            Algorithm::Crc16 => 0xFFFF,
            Algorithm::Crc32 => 0xFFFF_FFFF,
        }
    }
}

/// CRC 实例单例（HC32L13x）。
#[cfg(crc_ddl_v2_1)]
#[derive(Copy, Clone)]
pub struct CrcPeri {
    _private: (),
}

#[cfg(crc_ddl_v2_1)]
impl CrcPeri {
    /// 直接取得该实例，绕过 [`crate::init`] 的独占检查。
    ///
    /// # Safety
    ///
    /// 调用方须保证同一实例不被两处同时持有。
    pub const unsafe fn steal() -> crate::peripheral::Peri<'static, Self> {
        unsafe { crate::peripheral::Peri::new_unchecked(Self { _private: () }) }
    }
}

#[cfg(crc_ddl_v2_1)]
impl crate::peripheral::PeripheralType for CrcPeri {}

/// CRC-16/CRC-32 驱动（HC32L13x）。
///
/// 经 [`Crc::new`] 取得；门控（PERI_CLKEN.CRC，RM 3.5.9 位 26）在构造时
/// 开启。PERI_RESET 位 26（RM 4.2.2，R/W）复位默认为 1（正常工作），
/// 本驱动不操作该位；若他处将其清 0，模块将处于复位状态，须重新置 1
/// 方可使用。
#[cfg(crc_ddl_v2_1)]
pub struct Crc<'d> {
    /// 持有实例单例维持独占；寄存器访问经 PAC 全局常量。
    #[allow(dead_code)]
    peri: crate::peripheral::Peri<'d, CrcPeri>,
}

#[cfg(crc_ddl_v2_1)]
impl<'d> Crc<'d> {
    /// 接管 CRC 实例并开启其门控。编码方式在使用 [`Crc::init`] 时选择。
    pub fn new(peri: crate::peripheral::Peri<'d, CrcPeri>) -> Self {
        enable_peripheral(PeripheralGate::Crc, true);
        Self { peri }
    }

    /// 选择编码方式并初始化 CRC 计算（RM 23.4.1~23.4.4 Step1/Step2）。
    ///
    /// 向 CR.CR 写入算法编码、向 RESULT 写入对应初值（0xFFFF /
    /// 0xFFFF_FFFF）。每次新计算前必须调用。
    pub fn init(&mut self, algorithm: Algorithm) {
        crc_v2_1::init(algorithm);
    }

    /// 读取当前 CRC 计算结果（RESULT.RESULT，RM 23.5.3）。
    ///
    /// 编码模式下即本次序列的 CRC 值；CRC-16 时有效位为低 16 位
    /// （RM 23.4.1 Step4）。
    pub fn result(&self) -> u32 {
        crc_v2_1::result()
    }

    /// 编码模式一步完成（8 位字节序列）：init → 喂数据 → 返回 CRC 值。
    ///
    /// 等价于依次调用 [`Crc::init`]、[`Crc::feed_bytes`]、[`Crc::result`]。
    /// 空切片返回初值（0xFFFF / 0xFFFF_FFFF）。
    pub fn compute_bytes(&mut self, algorithm: Algorithm, data: &[u8]) -> u32 {
        self.init(algorithm);
        self.feed_bytes(data);
        self.result()
    }

    /// 编码模式一步完成（16 位半字序列）。
    ///
    /// 与 [`Crc::compute_bytes`] 接受按小端序列化后的同一字节序列等价
    /// （RM 23.3.3）。
    pub fn compute_u16(&mut self, algorithm: Algorithm, data: &[u16]) -> u32 {
        self.init(algorithm);
        self.feed_u16(data);
        self.result()
    }

    /// 编码模式一步完成（32 位字序列）。
    ///
    /// 与 [`Crc::compute_bytes`] 接受按小端序列化后的同一字节序列等价
    /// （RM 23.3.3）。
    pub fn compute_u32(&mut self, algorithm: Algorithm, data: &[u32]) -> u32 {
        self.init(algorithm);
        self.feed_u32(data);
        self.result()
    }

    /// 校验模式一步完成（8 位字节序列）：init → 喂数据 → 追加 `crc` →
    /// 返回 FLAG。
    ///
    /// 校验输入为「原始数据 + CRC 校验值」（RM 23.3.1）。`crc` 低
    /// `algorithm` 位有效，按算法位宽拆成字节追加（先低后高）；追加宽度
    /// 与数据写入位宽无关（与 SDK `CRCx_Check8` 一致）。返回 `true` 表示
    /// `CR.FLAG = 1`（校验正确）。
    pub fn check_bytes(&mut self, algorithm: Algorithm, data: &[u8], crc: u32) -> bool {
        self.init(algorithm);
        self.feed_bytes(data);
        crc_v2_1::append_crc(algorithm, crc);
        crc_v2_1::flag()
    }

    /// 校验模式一步完成（16 位半字序列）。
    pub fn check_u16(&mut self, algorithm: Algorithm, data: &[u16], crc: u32) -> bool {
        self.init(algorithm);
        self.feed_u16(data);
        crc_v2_1::append_crc(algorithm, crc);
        crc_v2_1::flag()
    }

    /// 校验模式一步完成（32 位字序列）。
    pub fn check_u32(&mut self, algorithm: Algorithm, data: &[u32], crc: u32) -> bool {
        self.init(algorithm);
        self.feed_u32(data);
        crc_v2_1::append_crc(algorithm, crc);
        crc_v2_1::flag()
    }
}

// ---------------------------------------------------------------------------
// 数据写入（CRC_DATA @0x80，只写；两版本寄存器语义一致，共用）
// ---------------------------------------------------------------------------

/// 数据写入的共用实现在文件尾部（`feed_*` 私有函数）；两版本
/// `Crc` 形态不同（v1 无生命周期、v2_1 持有 `Peri<'d, CrcPeri>`），
/// 公开 `feed_*` 方法分别定义在各版本的 impl 块中，rustdoc 按 cfg
/// 只展示当前后端的一份。

/// 按 8 位写入逐字节喂数据（CRC_DATA @0x80，RM 写入位宽 8bit 方式）。
#[cfg(crc_ddl_v1)]
impl Crc {
    /// 按 8 位写入逐字节喂数据（RM 20.5.3 8bit 写入方式）。
    pub fn feed_bytes(&mut self, data: &[u8]) {
        feed_bytes(data);
    }

    /// 按 16 位写入逐半字喂数据（RM 20.5.3 16bit 写入方式）。
    pub fn feed_u16(&mut self, data: &[u16]) {
        feed_u16(data);
    }

    /// 按 32 位写入逐字喂数据（RM 20.5.3 32bit 写入方式）。
    pub fn feed_u32(&mut self, data: &[u32]) {
        feed_u32(data);
    }
}

#[cfg(crc_ddl_v2_1)]
impl<'d> Crc<'d> {
    /// 按 8 位写入逐字节喂数据（RM 23.5.4 8bit 写入方式）。
    pub fn feed_bytes(&mut self, data: &[u8]) {
        feed_bytes(data);
    }

    /// 按 16 位写入逐半字喂数据（RM 23.5.4 16bit 写入方式）。
    pub fn feed_u16(&mut self, data: &[u16]) {
        feed_u16(data);
    }

    /// 按 32 位写入逐字喂数据（RM 23.5.4 32bit 写入方式）。
    pub fn feed_u32(&mut self, data: &[u32]) {
        feed_u32(data);
    }
}

/// CRC_DATA 寄存器地址（@0x80）。两版本布局一致（基址 0x4002_0900）。
#[cfg(any(crc_ddl_v1, crc_ddl_v2_1))]
fn data_ptr<T>() -> *mut T {
    pac::CRC.data().as_ptr() as *mut T
}

#[cfg(any(crc_ddl_v1, crc_ddl_v2_1))]
fn feed_bytes(data: &[u8]) {
    // safety: 地址为 CRC_DATA 寄存器（基址 + 0x80），按手册的字节写入
    // 方式操作；调用方持有单例，无并发访问。
    let ptr = data_ptr::<u8>();
    for &byte in data {
        unsafe { ptr.write_volatile(byte) };
    }
}

#[cfg(any(crc_ddl_v1, crc_ddl_v2_1))]
fn feed_u16(data: &[u16]) {
    // safety: 地址为 CRC_DATA 寄存器，半字对齐（基址 4 对齐）；调用方
    // 持有单例，无并发访问。
    let ptr = data_ptr::<u16>();
    for &word in data {
        unsafe { ptr.write_volatile(word) };
    }
}

#[cfg(any(crc_ddl_v1, crc_ddl_v2_1))]
fn feed_u32(data: &[u32]) {
    // safety: 地址为 CRC_DATA 寄存器，字对齐；调用方持有单例，无并发
    // 访问。
    let ptr = data_ptr::<u32>();
    for &word in data {
        unsafe { ptr.write_volatile(word) };
    }
}
