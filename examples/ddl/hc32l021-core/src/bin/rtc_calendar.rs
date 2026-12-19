//! RTC 日历进位与运行时设置：PA12 LED 亮表示进行中，熄灭表示通过。
//! 失败时 LED 保持点亮并停机；SWD 可读 RTC_STEP 判断失败步骤。
//! 每次复位都会覆盖原 RTC 日期。无需额外接线。

#![no_std]
#![no_main]

use core::sync::atomic::{AtomicU32, Ordering};
use cortex_m::{Peripherals, delay::Delay};
use cortex_m_rt::entry;
use hc32_ddl_hal::{
    Config, clock,
    gpio::{Drive, Level, Output},
    rtc::{DateTime, Error, Rtc},
};
use panic_halt as _;

/// 当前步骤；6 表示全部通过。
#[unsafe(no_mangle)]
pub static RTC_STEP: AtomicU32 = AtomicU32::new(0);

fn date(year: u16, month: u8, day: u8, weekday: u8) -> DateTime {
    DateTime {
        year,
        month,
        day,
        weekday,
        hour: 23,
        minute: 59,
        second: 58,
    }
}

fn wait_day(rtc: &mut Rtc<'_>, delay: &mut Delay, expected: DateTime) {
    // 逐次读快照，留足余量避免对 RCL 精度作额外假设。
    for _ in 0..30 {
        delay.delay_ms(200);
        let now = rtc.now().unwrap();
        if now.year == expected.year && now.month == expected.month && now.day == expected.day {
            assert_eq!(now.weekday, expected.weekday);
            assert_eq!(now.hour, 0);
            assert_eq!(now.minute, 0);
            return;
        }
    }
    panic!("RTC 日期未进位");
}

#[entry]
fn main() -> ! {
    let clock_config = clock::Config {
        rcl: Some(clock::RclFreq::Hpm32_768),
        ..Default::default()
    };
    let p = hc32_ddl_hal::init(Config {
        clock: Some(clock_config),
    });
    let mut led = Output::new(p.PA12, Level::Low, Drive::High);
    let mut delay = Delay::new(Peripherals::take().unwrap().SYST, clock::clocks().hclk.0);
    assert_eq!(clock::clocks().sys.0, 4_000_000);
    assert_eq!(clock::clocks().hclk.0, 4_000_000);
    let mut rtc = Rtc::new(p.RTC).unwrap();

    RTC_STEP.store(1, Ordering::Relaxed);
    rtc.start(date(2024, 2, 28, 3)).unwrap();
    wait_day(&mut rtc, &mut delay, date(2024, 2, 29, 4));

    RTC_STEP.store(2, Ordering::Relaxed);
    rtc.set_datetime(date(2023, 2, 28, 2)).unwrap();
    wait_day(&mut rtc, &mut delay, date(2023, 3, 1, 3));

    RTC_STEP.store(3, Ordering::Relaxed);
    assert_eq!(
        rtc.set_datetime(date(2023, 2, 29, 3)),
        Err(Error::InvalidDateTime)
    );
    rtc.set_datetime(date(2024, 12, 31, 2)).unwrap();
    wait_day(&mut rtc, &mut delay, date(2025, 1, 1, 3));

    RTC_STEP.store(4, Ordering::Relaxed);
    clock::init(&clock_config);
    assert_eq!(clock::clocks().sys.0, 4_000_000);
    let now = rtc.now().unwrap();
    assert_eq!((now.year, now.month, now.day, now.weekday), (2025, 1, 1, 3));

    RTC_STEP.store(5, Ordering::Relaxed);
    clock::init(&clock::Config::default());
    assert_eq!(rtc.now(), Err(Error::ClockNotConfigured));
    assert_eq!(
        rtc.set_datetime(date(2025, 1, 1, 3)),
        Err(Error::ClockNotConfigured)
    );

    RTC_STEP.store(6, Ordering::Relaxed);
    led.set_high();
    loop {
        cortex_m::asm::wfi();
    }
}
