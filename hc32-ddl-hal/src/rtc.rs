//! HC32L021 实时时钟（日历，RTC `ddl_v2_1`，RM Rev1.20 第 13 章）。
//!
//! 本驱动提供 24 小时制的日历计数。初始化会覆盖保留的 RTC 日期，普通复位
//! 不会清除 RTC；请只在需要重新设置时间时调用 `start`。日期以普通十进制
//! 数值表示，年份为 2000~2099，星期日为 0。在 `clock::Config::rcl` 中
//! 配置 32.768 kHz RCL；系统时钟可独立选择其他来源。
//! 接管保留的日历时只接受本驱动设置的 CKSEL=0b010。
//! `clock::init` 可重新配置时钟；使用 RTC 时重配也须保留 RCL 32.768 kHz。
//! 更换 RCL 档位期间的计数连续性手册未说明。

use crate::{
    clock::{self, PeripheralGate},
    pac,
    peripheral::Peri,
    time::PollTimeout,
};
use core::time::Duration;

/// RTC 实例。
#[derive(Copy, Clone)]
pub struct RtcPeri {
    _private: (),
}
impl crate::peripheral::PeripheralType for RtcPeri {}
impl RtcPeri {
    /// # Safety
    /// 调用方必须保证实例独占。
    pub unsafe fn steal() -> Peri<'static, Self> {
        unsafe { Peri::new_unchecked(Self { _private: () }) }
    }
}

/// 日期和时间，周日为 0，周六为 6。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DateTime {
    /// 2000 到 2099 年。
    pub year: u16,
    /// 1 到 12 月。
    pub month: u8,
    /// 月内日期。
    pub day: u8,
    /// 0 到 6，星期日为 0。
    pub weekday: u8,
    /// 0 到 23 时。
    pub hour: u8,
    /// 0 到 59 分。
    pub minute: u8,
    /// 0 到 59 秒。
    pub second: u8,
}
impl DateTime {
    fn valid(&self) -> bool {
        let max_day = match self.month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if self.year % 4 == 0 => 29,
            2 => 28,
            _ => 0,
        };
        (2000..=2099).contains(&self.year)
            && self.day >= 1
            && self.day <= max_day
            && self.weekday <= 6
            && self.hour <= 23
            && self.minute <= 59
            && self.second <= 59
    }
}
/// RTC 操作错误。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Error {
    /// 日期或 RTC 中的 BCD 数据无效。
    InvalidDateTime,
    /// 需要启用 32.768 kHz RCL，或 RTC 既有配置与驱动不兼容。
    ClockNotConfigured,
    /// 等待 RTC 的跨时钟域同步超时；WAIT 已清除。
    Timeout,
}
fn bcd(n: u8) -> u32 {
    ((n / 10) as u32) * 16 + (n % 10) as u32
}
fn decimal(n: u32) -> Result<u8, Error> {
    if n > 0x99 || n & 15 > 9 {
        return Err(Error::InvalidDateTime);
    }
    Ok(((n >> 4) * 10 + (n & 15)) as u8)
}
fn unlock() {
    pac::RTC.wpr().write(|w| w.0 = 0xca);
    pac::RTC.wpr().write(|w| w.0 = 0x53);
}
fn lock() {
    pac::RTC.wpr().write(|w| w.0 = 0xca);
    pac::RTC.wpr().write(|w| w.0 = 0);
}
fn wait_for(value: bool) -> Result<(), Error> {
    let mut timeout = PollTimeout::new(Duration::from_secs(1), clock::clocks().hclk.0);
    while pac::RTC.cr1().read().waitf() != value {
        if !timeout.tick() {
            return Err(Error::Timeout);
        }
    }
    Ok(())
}

/// RTC 日历句柄。构造时不会覆盖已保留的日历寄存器。
pub struct Rtc<'d> {
    _peri: Peri<'d, RtcPeri>,
}
impl<'d> Rtc<'d> {
    /// 打开寄存器门控。时钟配置须启用 32.768 kHz RCL。
    pub fn new(peri: Peri<'d, RtcPeri>) -> Result<Self, Error> {
        cortex_m::interrupt::free(|_| {
            if !clock::rtc_rcl_ready() {
                return Err(Error::ClockNotConfigured);
            }
            clock::enable_peripheral(PeripheralGate::Rtc, true);
            Ok(Self { _peri: peri })
        })
    }
    /// 停止计数，选择 RCL 和 24 小时制，设置日期后开始计数。
    ///
    /// 此操作覆盖保留的日期；不会清除已有闹钟或中断配置。
    pub fn start(&mut self, date: DateTime) -> Result<(), Error> {
        if !date.valid() {
            return Err(Error::InvalidDateTime);
        }
        cortex_m::interrupt::free(|_| {
            if !clock::rtc_rcl_ready() {
                return Err(Error::ClockNotConfigured);
            }
            unlock();
            pac::RTC.cr0().modify(|w| {
                w.set_start(false);
                w.set_ampm(true);
            });
            pac::RTC.cr1().modify(|w| {
                w.set_wait(false);
                w.set_cksel(2);
            });
            write_date(date);
            pac::RTC.cr0().modify(|w| w.set_start(true));
            lock();
            Ok(())
        })
    }
    /// 读取一致的日历快照。
    pub fn now(&mut self) -> Result<DateTime, Error> {
        cortex_m::interrupt::free(|_| {
            if !clock::rtc_rcl_ready() || pac::RTC.cr1().read().cksel() != 2 {
                return Err(Error::ClockNotConfigured);
            }
            unlock();
            let result = transaction(read_date);
            lock();
            result
        })
    }
    /// 运行期间设置日历，按手册 WAIT/WAITF 同步。
    pub fn set_datetime(&mut self, date: DateTime) -> Result<(), Error> {
        if !date.valid() {
            return Err(Error::InvalidDateTime);
        }
        cortex_m::interrupt::free(|_| {
            if !clock::rtc_rcl_ready()
                || pac::RTC.cr1().read().cksel() != 2
                || !pac::RTC.cr0().read().ampm()
            {
                return Err(Error::ClockNotConfigured);
            }
            unlock();
            let result = transaction(|| {
                write_date(date);
                Ok(())
            });
            lock();
            result
        })
    }
}
// 从设置 WAIT 到清除 WAIT 的整个过程不允许中断延长超过手册的一秒限制。
fn transaction<T>(f: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    cortex_m::interrupt::free(|_| {
        let running = pac::RTC.cr0().read().start();
        if running {
            pac::RTC.cr1().modify(|w| w.set_wait(true));
            if let Err(e) = wait_for(true) {
                pac::RTC.cr1().modify(|w| w.set_wait(false));
                return Err(e);
            }
        }
        let result = f();
        if running {
            pac::RTC.cr1().modify(|w| w.set_wait(false));
            wait_for(false)?;
        }
        result
    })
}

fn write_date(d: DateTime) {
    pac::RTC.sec().write(|w| w.0 = bcd(d.second));
    pac::RTC.min().write(|w| w.0 = bcd(d.minute));
    pac::RTC.hour().write(|w| w.0 = bcd(d.hour));
    pac::RTC.week().write(|w| w.0 = d.weekday as u32);
    pac::RTC.day().write(|w| w.0 = bcd(d.day));
    pac::RTC.mon().write(|w| w.0 = bcd(d.month));
    pac::RTC.year().write(|w| w.0 = bcd((d.year - 2000) as u8));
}
fn read_date() -> Result<DateTime, Error> {
    if !pac::RTC.cr0().read().ampm() {
        return Err(Error::InvalidDateTime);
    }
    let d = DateTime {
        second: decimal(pac::RTC.sec().read().0)?,
        minute: decimal(pac::RTC.min().read().0)?,
        hour: decimal(pac::RTC.hour().read().0)?,
        weekday: decimal(pac::RTC.week().read().0)?,
        day: decimal(pac::RTC.day().read().0)?,
        month: decimal(pac::RTC.mon().read().0)?,
        year: 2000 + decimal(pac::RTC.year().read().0)? as u16,
    };
    if d.valid() {
        Ok(d)
    } else {
        Err(Error::InvalidDateTime)
    }
}
