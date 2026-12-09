//! 真随机数发生器 TRNG（HC32L021，TRNG `ddl_v1`，基址 0x4000_8C00，
//! RM 第 21 章）。
//!
//! TRNG 用片内模拟随机源产生 64 位真随机数（RM 21.1/21.2.1），结果放在
//! 只读的 `DATA0`（低 32 位）与 `DATA1`（高 32 位）。无中断、无引脚，仅
//! 由 `PERI_CLKEN0.TRNG`（位 18，RM 6 章）门控；复位经
//! `PERI_RESET0.TRNG`（本驱动不做外设复位）。
//!
//! 生成控制（RM 21.4.2/21.4.3）：
//!
//! - `CR.RNGCIR_EN`：随机源电路使能（RM 21.4.2 写作 `TRNGCIR_EN`，SVD/PAC
//!   字段名为 `RNGCIR_EN`）；生成完成后推荐清零以省电（RM 21.3 步骤 11）；
//! - `CR.RNG_RUN`：写 1 启动一次 64 位生成，硬件完成后自清；读 1 表示
//!   正在生成；
//! - `MODE.LOAD`：是否从随机源装载新的初始值（1 = 真随机数，0 = 伪随
//!   机数）；
//! - `MODE.FDBK`：移位时反馈信号是否与随机源异或；
//! - `MODE.CNT`：反馈移位次数（0/8/16/32/64/128/256，0b111 禁止设置）。
//!
//! 本驱动按手册的固定序列操作，不开放任意 MODE 组合：上电第一次生成用
//! [`Trng::new`]（RM 21.3.1，`LOAD=1`、`FDBK=1`、256 次移位后改为
//! `LOAD=0`、`FDBK=0`、64 次），后续生成用 [`Trng::generate`]（RM
//! 21.3.2，第一段 `LOAD=0`）。两段都完成后读取 64 位结果。
//!
//! `RNG_RUN` 自清没有硬件超时：本驱动按 1 秒（HCLK 折算的轮询次数）等待，
//! 超时返回 [`Error::Timeout`]。RM 未给出生成耗时，SDK 用固定 0xFFFF 次
//! 轮询；超时后驱动不清 `RNGCIR_EN`（与 SDK 一致）：[`Trng::generate`] 可
//! 再次调用或复位外设后重试，[`Trng::new`] 超时则不返回句柄，需重新取得
//! 外设实例。
//!
//! ```no_run
//! use hc32_ddl_hal::trng::Trng;
//!
//! let p = hc32_ddl_hal::init(hc32_ddl_hal::Config::default());
//! let mut trng = Trng::new(p.TRNG).unwrap();
//! let random = trng.next_u64().unwrap();
//! ```

use core::time::Duration;

use crate::clock::{PeripheralGate, clocks, enable_peripheral};
use crate::pac;
use crate::peripheral::Peri;
use crate::time::PollTimeout;

/// `MODE.CNT`：移位 64 次（编码 0b100，RM 21.4.3）。
const CNT_SHIFT_64: u8 = 0b100;
/// `MODE.CNT`：移位 256 次（编码 0b110，RM 21.4.3）。
const CNT_SHIFT_256: u8 = 0b110;

/// 等待 `RNG_RUN` 自清的时间预算。
///
/// RM 未给出生成耗时；SDK 以固定 0xFFFF 次轮询等待。本驱动按 1 秒墙钟
/// 时间预算：默认 4 MHz 下约 50 万次轮询，远大于 SDK 的次数；最低的 RCL
/// 32.768 kHz 下约 4096 次轮询，但同样对应 1 秒。超时视为硬件异常。
const RUN_TIMEOUT: Duration = Duration::from_secs(1);

/// TRNG 操作错误。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Error {
    /// 等待 `CR.RNG_RUN` 自清超时（硬件未在预算内完成生成）。
    Timeout,
}

/// TRNG 外设单例。
#[derive(Copy, Clone)]
pub struct TrngPeri {
    _private: (),
}

impl crate::peripheral::PeripheralType for TrngPeri {}

impl TrngPeri {
    /// 直接取得该实例，绕过 [`crate::init`] 的独占检查。
    ///
    /// # Safety
    ///
    /// 调用方须保证同一实例不被两处同时持有。
    pub unsafe fn steal() -> Peri<'static, Self> {
        unsafe { Peri::new_unchecked(Self { _private: () }) }
    }
}

/// TRNG 驱动。
///
/// [`Trng::new`] 打开 `PERI_CLKEN0.TRNG` 门控并完成上电第一次生成
/// （RM 21.3.1），之后每次 [`Trng::next_u64`]/[`Trng::generate`] 重新生成
/// 一组 64 位随机数（RM 21.3.2）。构造成功后即可用 [`Trng::read_u64`]
/// 读取第一次的结果。
pub struct Trng<'d> {
    // 持有单例保证同一 TRNG 不被两处同时操作。
    #[allow(dead_code)]
    peri: Peri<'d, TrngPeri>,
}

impl<'d> Trng<'d> {
    /// 打开 TRNG 时钟并执行上电第一次生成（RM 21.3.1）。
    ///
    /// # Errors
    ///
    /// 等待 `RNG_RUN` 自清超过 [`RUN_TIMEOUT`] 时返回 [`Error::Timeout`]。
    pub fn new(peri: Peri<'d, TrngPeri>) -> Result<Self, Error> {
        enable_peripheral(PeripheralGate::Trng, true);
        run_first_generation()?;
        Ok(Self { peri })
    }

    /// 重新生成一组 64 位随机数（RM 21.3.2），结果留在 `DATA0/DATA1`。
    ///
    /// # Errors
    ///
    /// 等待 `RNG_RUN` 自清超时返回 [`Error::Timeout`]。
    pub fn generate(&mut self) -> Result<(), Error> {
        run_generation()
    }

    /// 生成并返回一个 64 位随机数（RM 21.3.2）。
    ///
    /// # Errors
    ///
    /// 等待 `RNG_RUN` 自清超时返回 [`Error::Timeout`]。
    pub fn next_u64(&mut self) -> Result<u64, Error> {
        self.generate()?;
        Ok(self.read_u64())
    }

    /// 生成并返回一个 32 位随机数。
    ///
    /// 硬件每次生成 64 位，本方法只取低 32 位（`DATA0`），高 32 位被丢
    /// 弃；需要全部熵时用 [`Trng::next_u64`]。
    ///
    /// # Errors
    ///
    /// 等待 `RNG_RUN` 自清超时返回 [`Error::Timeout`]。
    pub fn next_u32(&mut self) -> Result<u32, Error> {
        Ok(self.next_u64()? as u32)
    }

    /// 读取当前 64 位结果（`DATA1 << 32 | DATA0`），不触发新生成。
    ///
    /// 仅在至少一次生成成功后有意义：`DATA0`/`DATA1` 的复位值未定义
    /// （RM 21.4.4/21.4.5 写作 0xXXXXXXXXX）。
    pub fn read_u64(&self) -> u64 {
        let (low, high) = self.read_words();
        ((high as u64) << 32) | low as u64
    }

    /// 读取当前 `(DATA0, DATA1)` 原始字，不触发新生成。
    pub fn read_words(&self) -> (u32, u32) {
        (
            pac::TRNG.data0().read().data0(),
            pac::TRNG.data1().read().data1(),
        )
    }

    /// 硬件是否正在生成（`CR.RNG_RUN` 读值为 1，RM 21.4.2）。
    pub fn is_busy(&self) -> bool {
        pac::TRNG.cr().read().rng_run()
    }
}

/// 配置 `MODE` 的三个字段（RM 21.4.3），其余位保持不变。
fn configure(load: bool, fdbk: bool, cnt: u8) {
    pac::TRNG.mode().modify(|w| {
        w.set_load(load);
        w.set_fdbk(fdbk);
        w.set_cnt(cnt);
    });
}

/// 打开随机源电路（RM 21.3 步骤 1）。
fn source_on() {
    pac::TRNG.cr().modify(|w| w.set_rngcir_en(true));
}

/// 关闭随机源电路省电（RM 21.3 步骤 11）。
fn source_off() {
    pac::TRNG.cr().modify(|w| w.set_rngcir_en(false));
}

/// 启动一次生成并等待硬件清 `RNG_RUN`（RM 21.3 步骤 5/9）。
fn run_and_wait() -> Result<(), Error> {
    pac::TRNG.cr().modify(|w| w.set_rng_run(true));
    let mut timeout = PollTimeout::new(RUN_TIMEOUT, clocks().hclk.0);
    while pac::TRNG.cr().read().rng_run() {
        if !timeout.tick() {
            return Err(Error::Timeout);
        }
    }
    Ok(())
}

/// 上电第一次生成序列（RM 21.3.1）。
fn run_first_generation() -> Result<(), Error> {
    source_on();
    // 步骤 2~5：装载初始值、反馈异或、移位 256 次。
    configure(true, true, CNT_SHIFT_256);
    run_and_wait()?;
    // 步骤 6~9：不装载、不异或、移位 64 次。
    configure(false, false, CNT_SHIFT_64);
    run_and_wait()?;
    // 步骤 11：关闭随机源省电。
    source_off();
    Ok(())
}

/// 非首次生成序列（RM 21.3.2）。
fn run_generation() -> Result<(), Error> {
    source_on();
    // 步骤 2~5：不装载初始值、反馈异或、移位 256 次。
    configure(false, true, CNT_SHIFT_256);
    run_and_wait()?;
    // 步骤 6~7：不异或、移位 64 次。
    configure(false, false, CNT_SHIFT_64);
    run_and_wait()?;
    // 步骤 9：关闭随机源省电。
    source_off();
    Ok(())
}
