//! LPUART0 停止位：1 位 / 1.5 位 / 2 位，验证回环并给出实测波形期望。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：PA11（第 16 脚，LPUART0_TXD，
//! DS Rev1.20 表 3-2 端口复用表的 AF5）直接短接到 PA10（第 15 脚，
//! LPUART0_RXD，同表 AF5）。
//!
//! 预期现象：LED（PA12，第 20 脚，低电平点亮）在测试期间点亮，
//! 全部断言通过后熄灭；任一断言失败时程序停机，LED 保持点亮。
//!
//! 每种停止位配置下例程做两件事：
//!
//! 1. 回环收发若干字节并逐字节比对，确认加长停止位后接收仍正常；
//! 2. 连发一串 0x00（数据位全 0），此时 PA11 上的高电平脉冲宽度
//!    就是停止位宽度，用示波器或逻辑分析仪量出来与下表比对：
//!
//!    | 停止位 | 115200 baud 下的高脉冲宽度 | 9600 baud 下的高脉冲宽度 |
//!    | --- | --- | --- |
//!    | 1 位 | 8.68 µs | 104.2 µs |
//!    | 1.5 位 | 13.02 µs | 156.3 µs |
//!    | 2 位 | 17.36 µs | 208.3 µs |
//!
//!    （位周期 = 1 / 波特率；1.5 位与 2 位停止位按 RM 15.5.3 的
//!    `SCON.STOPBIT` 编码 0b01 / 0b10 实现。）
//!
//! 覆盖的审阅清单条目：A5（停止位 1 / 1.5 / 2，1.5 位的线波形待实测）。
//!
//! 板测状态：**未板测**，停止位实际线波形待上板用示波器/逻辑分析仪
//! 测量。

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::delay::Delay;

use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::lpuart::{Config, Lpuart, Lpuart0, StopBits};
use hc32_ddl_hal::peripherals::{PA10, PA11};
use hc32_ddl_hal::{Config as HalConfig, clock};

/// 波特率。
const BAUDRATE: u32 = 115_200;

/// 连发 0x00 的字节数（约 0.36 s @115200），供示波器抓波形。
const BURST: usize = 4096;

/// 回环比对的报文。
const PATTERN: &[u8] = b"stop-bit check\r\n";

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(HalConfig::default());
    // 只取 LED 引脚，其余单例随 `..` 释放；LPUART0 与 PA10/PA11
    // 统一用 `steal()` 重新取得，保证任一时刻只有一个持有者。
    let hc32_ddl_hal::peripherals::Peripherals { PA12, .. } = p;
    let mut led = Output::new(PA12, Level::High, Drive::High);
    let cp = unsafe { cortex_m::Peripherals::steal() };
    let mut delay = Delay::new(cp.SYST, clock::clocks().hclk.0);
    led.set_low();

    run(StopBits::One, &mut delay);
    run(StopBits::OnePointFive, &mut delay);
    run(StopBits::Two, &mut delay);

    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}

/// 以指定停止位配置跑一遍回环与连发。
fn run(stop_bits: StopBits, delay: &mut Delay) {
    // safety: 单线程例程，上一个实例已析构，同名单例没有第二个持有者。
    let mut uart = Lpuart::new(
        unsafe { Lpuart0::steal() },
        unsafe { PA11::steal() },
        unsafe { PA10::steal() },
        Config {
            baudrate: BAUDRATE,
            stop_bits,
            ..Config::default()
        },
    )
    .expect("LPUART0 应能配置");

    // 1) 回环比对：加长停止位后接收仍应正常。接收缓存只有一帧
    //    （RM 15.3.8），必须「发一个、收一个」交替进行。
    for &expected in PATTERN {
        uart.blocking_write(expected).expect("回环发送失败");
        let got = uart.blocking_read().expect("回环接收失败");
        assert_eq!(got, expected, "回显字节不一致");
    }

    // 2) 连发 0x00：数据位全 0，PA11 上的高脉冲即停止位。
    //    接收缓存只有一帧（RM 15.3.8），连发期间收到的字节会被
    //    覆盖，这里不校验接收内容。
    for _ in 0..BURST {
        uart.blocking_write(0x00).expect("连发失败");
    }

    // 留一点空闲时间，便于示波器看清帧间间隔。
    delay.delay_ms(50);
}
