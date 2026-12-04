//! LPUART0 轮询回环：两档波特率（115200 / 9600）收发回显并断言。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：PA11（第 16 脚，LPUART0_TXD，
//! DS Rev1.20 表 3-2 端口复用表的 AF5）直接短接到 PA10（第 15 脚，
//! LPUART0_RXD，同表 AF5）。PA10 的内部上拉由驱动默认打开
//! （RM 15.4.2 步骤 1），不接外部对端时 RXD 仍被上拉为高电平。
//!
//! 预期现象：LED（PA12，第 20 脚，低电平点亮）在测试期间点亮，
//! 全部断言通过后熄灭；任一断言失败时程序停机，LED 保持点亮。
//! 用示波器或逻辑分析仪测 PA11 的位周期，与例程报告的
//! `baudrate()` 实际值比对（见 README 的「波特率实测方法」）。
//!
//! 覆盖的审阅清单条目：A1（轮询收发回环，115200 与 9600 两档）、
//! A5 的波特率部分、C17（复位默认 4 MHz 时钟下的最低可用波特率）。
//!
//! 本例程不配置时钟树，保持复位默认 RC48M 4 MHz（RM 6.6.2）。

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::{Peripherals, delay::Delay};

use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::lpuart::{Config, Lpuart, Lpuart0};
use hc32_ddl_hal::peripherals::{PA10, PA11};
use hc32_ddl_hal::{Config as HalConfig, clock, pac};

/// 回环测试用的报文。
const PATTERN: &[u8] = b"HC32L021 LPUART0 loopback\r\n";

/// 复位默认时钟（RC48M 4 MHz）下的最低可用波特率。
///
/// RM 15.3.4：波特率 = `f_SCLK / (OVER × SCNT)`，本驱动固定
/// `OVER = 4`（RM 15.5.3 编码 0b10），`SCNT` 为 16 位寄存器，
/// 故波特率下限为 `PCLK / (4 × 65535)`；PCLK = 4 MHz 时是
/// 15.26 baud，取整后 15 baud 不可配（`SCNT` 溢出）、16 baud 可配。
const LOWEST_BAUD: u32 = 16;
/// 低一档的波特率：应当因 `SCNT` 溢出而构造失败。
const BELOW_LOWEST_BAUD: u32 = 15;

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(HalConfig::default());
    // 只取 LED 引脚，其余单例（PA10/PA11/LPUART0 等）随 `..` 一并
    // 释放：下面要用不同波特率反复重建 LPUART0 实例，统一走
    // `steal()` 重新取得，保证任一时刻只有一个持有者。
    let hc32_ddl_hal::peripherals::Peripherals { PA12, .. } = p;
    let mut led = Output::new(PA12, Level::High, Drive::High);
    let mut delay = Delay::new(Peripherals::take().unwrap().SYST, clock::clocks().hclk.0);
    led.set_low();

    // C17：复位默认时钟（4 MHz）下的波特率下限边界。
    check_lowest_baudrate();

    // A1：115200 与 9600 两档轮询回环。
    echo_at(115_200);
    echo_at(9_600);

    // 全部通过：LED 熄灭。
    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}

/// 校验当前时钟下的最低可用波特率边界。
///
/// `Lpuart::new` 先算波特率再动硬件，配置失败不会留下副作用
/// （驱动文档），因此失败档可以直接丢弃。
fn check_lowest_baudrate() {
    let pclk = clock::clocks().pclk.0;
    assert_eq!(pclk, 4_000_000, "复位默认时钟应为 RC48M 4 MHz");

    // 低一档：SCNT = round(4e6 / (4 × 15)) = 66667 > 65535 → 构造失败。
    let too_low = Lpuart::new(
        unsafe { Lpuart0::steal() },
        unsafe { PA11::steal() },
        unsafe { PA10::steal() },
        Config {
            baudrate: BELOW_LOWEST_BAUD,
            ..Config::default()
        },
    );
    assert!(
        too_low.is_err(),
        "{BELOW_LOWEST_BAUD} baud 在 4 MHz 下应因 SCNT 溢出而构造失败"
    );

    // 最低可用档：SCNT = round(4e6 / (4 × 16)) = 62500 → 可配，
    // 实际波特率 = 4e6 / (4 × 62500) = 16 Hz，量化误差为 0。
    let lowest = Lpuart::new(
        unsafe { Lpuart0::steal() },
        unsafe { PA11::steal() },
        unsafe { PA10::steal() },
        Config {
            baudrate: LOWEST_BAUD,
            ..Config::default()
        },
    )
    .expect("最低可用波特率应能配置");
    assert_eq!(lowest.baudrate(), LOWEST_BAUD);
}

/// 在指定波特率下做一次「发送 → 回读 → 逐字节比对」的回环。
///
/// 每次调用都重新构造 LPUART0 实例：波特率在 `SCON.OVER` 与
/// `SCNT` 里，只能在构造时确定。
fn echo_at(baudrate: u32) {
    // 上一个实例已随上一轮调用结束而释放，这里重新取得单例。
    // safety: 单线程例程，上一个实例已析构，同一单例没有第二个持有者。
    let mut uart = Lpuart::new(
        unsafe { Lpuart0::steal() },
        unsafe { PA11::steal() },
        unsafe { PA10::steal() },
        Config {
            baudrate,
            ..Config::default()
        },
    )
    .expect("LPUART0 应能配置该波特率");

    // 实际波特率与目标值的量化误差（RM 15.3.4：SCNT 只能取整数）。
    // 取整带来的相对误差上界是 1/(2×SCNT)：复位默认 4 MHz 下
    // 115200 的 SCNT 只有 9，量化误差达 −3.55 %（实际 111111），
    // 这是波特率发生器的固有精度，不是驱动缺陷。
    let actual = uart.baudrate();
    let scnt = pac::LPUART0.scnt().read().scnt() as i64;
    let rel = (actual as i64 - baudrate as i64).abs() * 10_000 / baudrate as i64;
    assert!(
        rel <= 10_000 / (2 * scnt) + 1,
        "波特率量化误差应不超过 1/(2×SCNT)，目标 {baudrate}，实际 {actual}，SCNT {scnt}"
    );

    // LPUART 的接收缓存只有一帧（RM 15.3.8：保持已收帧直到下一帧的
    // 停止位到达），所以必须「发一个、收一个」交替进行，不能先发完
    // 整段再回读。
    for &expected in PATTERN {
        uart.blocking_write(expected).expect("回环发送失败");
        let got = uart.blocking_read().expect("回环接收失败");
        assert_eq!(got, expected, "回显字节不一致");
    }
}
