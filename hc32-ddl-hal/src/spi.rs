//! HC32L021 SPI 主机，8 位全双工阻塞传输。
//!
//! 片选由应用使用 GPIO 管理；`SpiBus` 不自行控制片选。SCK/MOSI/MISO
//! 根据 DS Rev1.20 表 3-2 选择，PA13 用于 MISO 时需先释放 SWD。
//! 使用中的 EXTH 或 XTL 引脚不能同时作为 SPI 引脚。

use crate::{
    clock::{self, PeripheralGate},
    gpio::{self, OutputLevel, Pull},
    pac,
    peripheral::{Peri, PeripheralType},
};
use core::marker::PhantomData;
use embedded_hal::spi::{ErrorKind, ErrorType, MODE_0, Mode, Phase, Polarity, SpiBus};

/// SPI 外设单例。
#[derive(Copy, Clone)]
pub struct SpiPeri {
    _private: (),
}
impl PeripheralType for SpiPeri {}
impl SpiPeri {
    /// 绕过独占检查取得 SPI。
    ///
    /// # Safety
    /// 调用者必须确保 SPI 不存在其他持有者。
    pub unsafe fn steal() -> Peri<'static, Self> {
        unsafe { Peri::new_unchecked(Self { _private: () }) }
    }
}

/// 时钟线引脚。
pub trait SckPin: gpio::Pin {
    fn af(&self) -> u8;
}
/// 主机输出线引脚。
pub trait MosiPin: gpio::Pin {
    fn af(&self) -> u8;
}
/// 主机输入线引脚。
pub trait MisoPin: gpio::Pin {
    fn af(&self) -> u8;
}

/// SPI 配置。
#[derive(Clone, Copy)]
pub struct Config {
    /// SCK 上限频率，实际频率不会超过此值。
    pub frequency: crate::Hertz,
    /// 时钟相位与极性。
    pub mode: Mode,
    /// 先传输最低有效位。
    pub lsb_first: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            frequency: crate::Hertz(1_000_000),
            mode: MODE_0,
            lsb_first: false,
        }
    }
}
/// 请求频率无法由 PCLK/2 到 PCLK/128 实现。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ConfigError;
/// SPI 传输错误。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Error {
    Overrun,
    ModeFault,
    Timeout,
    /// 先前传输失败，实例已复位；请丢弃后重新构造。
    ResetRequired,
}
impl embedded_hal::spi::Error for Error {
    fn kind(&self) -> ErrorKind {
        match self {
            Self::Overrun => ErrorKind::Overrun,
            Self::ModeFault => ErrorKind::ModeFault,
            Self::Timeout | Self::ResetRequired => ErrorKind::Other,
        }
    }
}
// PERI_RESET0 为多个外设共用的 RMW 寄存器。0 保持 SPI 复位。
fn set_reset(asserted: bool) {
    cortex_m::interrupt::free(|_| {
        pac::SYSCTRL
            .peri_reset0()
            .modify(|w| w.set_spi_rst(!asserted));
    });
}
/// 阻塞 SPI 主机。
///
/// 传输错误后硬件保持复位，对象后续返回 `ResetRequired`。
/// 丢弃对象并重新构造可重新启用；出错时从设备可能收到不完整帧。
pub struct Spi<'d> {
    _peri: Peri<'d, SpiPeri>,
    _pins: PhantomData<&'d mut ()>,
    frequency: crate::Hertz,
    failed: bool,
}
impl<'d> Spi<'d> {
    /// 配置全双工主机，片选由单独的 GPIO 控制。
    pub fn new(
        peri: Peri<'d, SpiPeri>,
        sck: Peri<'d, impl SckPin>,
        mosi: Peri<'d, impl MosiPin>,
        miso: Peri<'d, impl MisoPin>,
        config: Config,
    ) -> Result<Self, ConfigError> {
        let pclk = clock::clocks().pclk.0;
        let brr = (0..=6)
            .find(|b| (pclk as u64) <= (config.frequency.0 as u64) * (2u64 << b))
            .ok_or(ConfigError)?;
        clock::enable_peripheral(PeripheralGate::Spi, true);
        // RM 6.6.11：先复位再释放，清除先前实例可能残留的传输。
        set_reset(true);
        set_reset(false);
        clock::sysctrl_v2_3::modify_sysctrl1(|w| w.set_spi_pctrl(false));
        gpio::set_pin_af(
            sck.pin_id(),
            sck.af(),
            false,
            Pull::None,
            if config.mode.polarity == Polarity::IdleHigh {
                OutputLevel::High
            } else {
                OutputLevel::Keep
            },
        );
        gpio::set_pin_af(
            mosi.pin_id(),
            mosi.af(),
            false,
            Pull::None,
            OutputLevel::Keep,
        );
        gpio::set_pin_af(
            miso.pin_id(),
            miso.af(),
            true,
            Pull::None,
            OutputLevel::Keep,
        );
        pac::SPI.cr1().write_value(pac::spi_ddl_v2_1::regs::Cr1(0));
        pac::SPI.icr().write_value(pac::spi_ddl_v2_1::regs::Icr(0));
        pac::SPI.cr0().write(|w| {
            w.set_brr(brr);
            w.set_cpha(config.mode.phase == Phase::CaptureOnSecondTransition);
            w.set_cpol(config.mode.polarity == Polarity::IdleHigh);
            w.set_mstr(true);
            w.set_lsbf(config.lsb_first);
            w.set_width(7);
            w.set_ssm(true);
        });
        pac::SPI.ssi().write(|w| w.set_ssi(true));
        pac::SPI.cr0().modify(|w| w.set_en(true));
        Ok(Self {
            _peri: peri,
            _pins: PhantomData,
            frequency: crate::Hertz(pclk / (2 << brr)),
            failed: false,
        })
    }
    /// 实际 SCK 频率。
    pub fn frequency(&self) -> crate::Hertz {
        self.frequency
    }
    fn wait(&mut self, ready: impl Fn(pac::spi_ddl_v2_1::regs::Sr) -> bool) -> Result<(), Error> {
        if self.failed {
            return Err(Error::ResetRequired);
        }
        for _ in 0..1_000_000u32 {
            let s = pac::SPI.sr().read();
            if s.ovf() {
                return self.fail(Error::Overrun);
            }
            if s.modf() {
                return self.fail(Error::ModeFault);
            }
            if ready(s) {
                return Ok(());
            }
        }
        self.fail(Error::Timeout)
    }
    fn fail(&mut self, error: Error) -> Result<(), Error> {
        // 保持硬件复位，防止旧帧在错误返回后产生迟到的 RXNE。
        set_reset(true);
        self.failed = true;
        Err(error)
    }
    fn exchange(&mut self, value: u8) -> Result<u8, Error> {
        self.wait(|s| s.txe())?;
        pac::SPI.dr().write(|w| w.set_dr(value as u16));
        self.wait(|s| s.rxne())?;
        Ok(pac::SPI.dr().read().dr() as u8)
    }
}
impl Drop for Spi<'_> {
    fn drop(&mut self) {
        set_reset(true);
    }
}
impl ErrorType for Spi<'_> {
    type Error = Error;
}
impl SpiBus<u8> for Spi<'_> {
    fn read(&mut self, words: &mut [u8]) -> Result<(), Error> {
        if self.failed {
            return Err(Error::ResetRequired);
        }
        for x in words {
            *x = self.exchange(0)?;
        }
        Ok(())
    }
    fn write(&mut self, words: &[u8]) -> Result<(), Error> {
        if self.failed {
            return Err(Error::ResetRequired);
        }
        for &x in words {
            self.exchange(x)?;
        }
        Ok(())
    }
    fn transfer(&mut self, read: &mut [u8], write: &[u8]) -> Result<(), Error> {
        if self.failed {
            return Err(Error::ResetRequired);
        }
        for i in 0..read.len().max(write.len()) {
            let r = self.exchange(write.get(i).copied().unwrap_or(0))?;
            if let Some(x) = read.get_mut(i) {
                *x = r;
            }
        }
        Ok(())
    }
    fn transfer_in_place(&mut self, words: &mut [u8]) -> Result<(), Error> {
        if self.failed {
            return Err(Error::ResetRequired);
        }
        for x in words {
            *x = self.exchange(*x)?;
        }
        Ok(())
    }
    fn flush(&mut self) -> Result<(), Error> {
        self.wait(|s| !s.busy())
    }
}

#[cfg(feature = "hc32l021-20pin")]
use crate::peripherals::{PA01, PA06, PA08};
use crate::peripherals::{PA02, PA03, PA09, PA10, PA11, PA13};
macro_rules! pin {
    ($pin:ty, $trait:ident, $af:expr) => {
        impl $trait for $pin {
            fn af(&self) -> u8 {
                $af
            }
        }
    };
}
pin!(PA03, SckPin, 6);
pin!(PA10, SckPin, 1);
pin!(PA02, MosiPin, 6);
pin!(PA09, MosiPin, 5);
pin!(PA11, MosiPin, 1);
pin!(PA13, MisoPin, 1);
#[cfg(feature = "hc32l021-20pin")]
pin!(PA06, SckPin, 5);
#[cfg(feature = "hc32l021-20pin")]
pin!(PA01, MisoPin, 6);
#[cfg(feature = "hc32l021-20pin")]
pin!(PA08, MisoPin, 5);
