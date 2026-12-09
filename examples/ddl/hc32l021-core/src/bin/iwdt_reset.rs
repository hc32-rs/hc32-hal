//! IWDT 溢出复位与复位源查询：看门狗溢出复位芯片，复位后经
//! `RESET_FLAG.IWDT` 确认复位来源（无需外部接线）。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：**无需任何外部接线**，
//! 仅用板上 PA12（第 20 脚）的低电平点亮 LED 作指示（阳极接 VCC、
//! 阴极经限流电阻接 PA12，输出 0 亮、输出 1 灭）。
//!
//! 预期现象（烧录后循环两轮，可反复复位复位键从头观察）：
//!
//! 1. 首轮上电（复位标志里没有 IWDT 位）：LED 先常亮配置 IWDT，随后
//!    按约 1 s 周期喂狗 4 次（LED 慢闪 4 次指示运行中）；之后停止喂狗、
//!    LED 熄灭，IWDT 在约 3.2 s 内溢出并复位芯片；
//! 2. 次轮（IWDT 复位后）：`Iwdt::reset_caused_by_iwdt` 读到
//!    `RESET_FLAG.IWDT` 置位，LED 连闪 3 次（与 SDK 例程
//!    `example/iwdt/iwdt_reset` 的 `LED_BLINK` 指示一致）表示「上次
//!    复位来自 IWDT」，随后 LED 熄灭停机等待复位。再次手动复位芯片
//!    会重新进入第 1 轮（复位标志已在该分支里清除）。
//!
//! 溢出时间口径：`Prescaler::Div32` × 重载值 999 →
//! `Config::timeout_millis()` = 3200 ms，按 RM Rev1.20 表 14-1 的
//! **(ARR + 1) 拍**口径（1000 拍 × 3.2 ms/拍）；SDK 例程 `iwdt_reset`
//! 的注释按 ARR 拍计（(1000/10000)×32 = 3.2 s），与 RM 口径相差一拍，
//! 见差异台账 `docs/sdk-doc-discrepancies/hc32l021.md` 的 IWDT 溢出
//! 时间条目。RC10K 为低精度 RC（±50%，DS Rev1.20 表 5-15），喂狗周期
//! 取标称溢出时间的约 1/3（1 s < 3.2 s ÷ 2），留足余量。
//!
//! 本例程走 `hc32_ddl_hal::init` 默认时钟路径（RC48M 4 MHz，与
//! `blinky` 相同）；IWDT 由独立的 RC10K 驱动，与系统时钟树无关
//! （RM Rev1.20 14.1）。IWDT 复位后 `SR.RUN` 复位值为 0
//! （RM Rev1.20 14.5.5），看门狗不会在停机分支里再次复位芯片。

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::{Peripherals, delay::Delay};

use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::iwdt;
use hc32_ddl_hal::{Config, clock};

/// 喂狗周期（约 1 s）：取标称溢出时间 3.2 s 的约 1/3，满足驱动文档
/// 「建议在半个溢出时间内喂狗」的余量要求。
const FEED_PERIOD_MS: u32 = 1000;
/// 停止喂狗前的喂狗次数（LED 慢闪次数）。
const FEED_COUNT: u32 = 4;

#[entry]
fn main() -> ! {
    // 默认时钟路径：RC48M 4 MHz、不分频（RM 6.6.2 SYSCTRL0 复位值）。
    let p = hc32_ddl_hal::init(Config::default());
    debug_assert_eq!(clock::clocks().hclk.0, 4_000_000);

    let mut delay = Delay::new(Peripherals::take().unwrap().SYST, clock::clocks().hclk.0);
    // 低电平点亮：初始输出高电平 = LED 熄灭。
    let mut led = Output::new(p.PA12, Level::High, Drive::High);

    // RM 6.6.8：程序判断本次复位源后应清除该寄存器——`clear = true`
    // 顺带写 0 清除 IWDT 位，下次 IWDT 复位后仍能再次区分两个分支。
    if iwdt::Iwdt::reset_caused_by_iwdt(true) {
        // 上次复位来自 IWDT：连闪 3 次后熄灭停机（SDK iwdt_reset 例程
        // 同款「复位来源 IWDT」指示）。
        for _ in 0..3 {
            led.set_low();
            delay.delay_ms(150);
            led.set_high();
            delay.delay_ms(150);
        }
        led.set_high();
        loop {
            delay.delay_ms(500);
        }
    }

    // 独立看门狗模式（window = None，驱动强制写 WINR = 0xFFF）：
    // Div32 × 重载 999，标称溢出 (999 + 1) × 3.2 ms = 3200 ms。
    let config = iwdt::Config::reset(iwdt::Prescaler::Div32, 999);
    assert_eq!(
        config.timeout_millis(),
        3200,
        "Div32 × (999 + 1) 拍按 RM 表 14-1 口径应为 3200 ms"
    );
    let mut wdt = iwdt::Iwdt::new(config);
    assert!(
        iwdt::Iwdt::is_running(),
        "Iwdt::new 写入 0xCCCC 后 SR.RUN 应置位"
    );

    // 约 1 s 周期喂狗 4 次，LED 慢闪指示运行中。
    for _ in 0..FEED_COUNT {
        wdt.feed();
        led.set_low();
        delay.delay_ms(FEED_PERIOD_MS / 2);
        led.set_high();
        delay.delay_ms(FEED_PERIOD_MS / 2);
    }

    // 停止喂狗：LED 熄灭，IWDT 在约 3.2 s（RC10K ±50% 实际更长/更短）
    // 内溢出并复位芯片，复位后重新上电进入复位标志分支。
    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}
