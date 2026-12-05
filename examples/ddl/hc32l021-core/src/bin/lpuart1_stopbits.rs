//! LPUART1 停止位（调试器 CDC 串口版）：1 位 / 1.5 位 / 2 位，回环验证。
//!
//! 例程所需接线与 `lpuart1_echo` 相同：PA01（第 2 脚，LPUART1_TXD）→
//! 调试器串口 RX；调试器串口 TX → PA02（第 3 脚，LPUART1_RXD）。
//! 回环由主机侧代理完成：非 0x00 的字节原样发回，0x00 一律丢弃
//! （主机侧脚本见本包 `uart_proxy.py`）。
//!
//! 系统时钟配到 RC48M 48 MHz（理由见 `lpuart1_echo` 文档注释：
//! 4 MHz 下 115200 的量化误差跨 CDC 会帧尾采错）。
//!
//! 每种停止位配置下例程做两件事：
//!
//! 1. 回环收发若干字节并逐字节比对，确认加长停止位后接收仍正常；
//! 2. 连发一串 0x00（数据位全 0），此时 PA01 上的高电平脉冲宽度
//!    就是停止位宽度，用示波器或逻辑分析仪在 PA01 上量出来与下表
//!    比对（主机代理侧连 CDC 都经过，量不到波形）：
//!
//!    | 停止位 | 115200 baud 下的高脉冲宽度 |
//!    | --- | --- |
//!    | 1 位 | 8.68 µs |
//!    | 1.5 位 | 13.02 µs |
//!    | 2 位 | 17.36 µs |
//!
//!    （位周期 = 1 / 波特率；1.5 位与 2 位停止位按 RM 15.5.3 的
//!    `SCON.STOPBIT` 编码 0b01 / 0b10 实现。本例程实测 48 MHz 下
//!    115200 → `SCNT` = 104 → 实际 115384 baud，上表宽度按 115200
//!    标称值给出。）
//!
//! 覆盖的审阅清单条目：A5（停止位 1 / 1.5 / 2，1.5 位的线波形待实测）。

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::delay::Delay;

use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::lpuart::{Config, Lpuart, Lpuart1, StopBits};
use hc32_ddl_hal::peripherals::{PA01, PA02};
use hc32_ddl_hal::{Config as HalConfig, clock};

/// 波特率。
const BAUDRATE: u32 = 115_200;

/// 连发 0x00 的字节数（约 0.36 s @115200），供示波器抓波形。
const BURST: usize = 4096;

/// 回环比对的报文。
const PATTERN: &[u8] = b"stop-bit check\r\n";

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(HalConfig {
        clock: Some(clock::Config {
            rc48m: clock::Rc48mFreq::Mhz48,
            ..Default::default()
        }),
    });
    debug_assert_eq!(clock::clocks().hclk.0, 48_000_000);
    // 只取 LED 引脚，其余单例随 `..` 释放；LPUART1 与 PA01/PA02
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
        unsafe { Lpuart1::steal() },
        unsafe { PA01::steal() },
        unsafe { PA02::steal() },
        Config {
            baudrate: BAUDRATE,
            stop_bits,
            ..Config::default()
        },
    )
    .expect("LPUART1 应能配置");

    // 1) 回环比对：加长停止位后接收仍应正常。接收缓存只有一帧
    //    （RM 15.3.8），必须「发一个、收一个」交替进行；经调试器
    //    CDC 转发时每字节约 1~3 ms 往返，阻塞读没有超时，任意延迟
    //    都能等。
    for &expected in PATTERN {
        uart.blocking_write(expected).expect("回环发送失败");
        let got = uart.blocking_read().expect("回环接收失败");
        assert_eq!(got, expected, "回显字节不一致");
    }

    // 2) 连发 0x00：数据位全 0，PA01 上的高脉冲即停止位。代理把
    //    0x00 全部丢弃，不会回发；接收缓存只有一帧（RM 15.3.8），
    //    连发期间收到的字节会被覆盖，这里不校验接收内容。
    for _ in 0..BURST {
        uart.blocking_write(0x00).expect("连发失败");
    }

    // 留一点空闲时间，便于示波器看清帧间间隔。
    delay.delay_ms(50);
}
