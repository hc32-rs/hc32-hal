//! LPUART0 帧错误注入：RXD 被拉低产生 break，验证 `ISR.FE` 与 `Err(Frame)`。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：PA11（第 16 脚，LPUART0_TXD，
//! DS Rev1.20 表 3-2 端口复用表的 AF5）直接短接到 PA10（第 15 脚，
//! LPUART0_RXD，同表 AF5）。PA10 的内部上拉由驱动默认打开
//! （RM 15.4.2 步骤 1），空闲时把 RXD 拉高。
//!
//! 预期现象：LED（PA12，第 20 脚，低电平点亮）在测试期间点亮；
//! 全部断言通过后，LED 用「分隔闪 + 8 位二进制」显示帧错误后
//! `SBUF` 里的实际字节（低字节在前），随后熄灭。任何断言失败时
//! 程序停机，LED 保持点亮。
//!
//! break 的注入方式：LPUART0 配好后，把 **TXD 脚 PA11 改配成 GPIO
//! 开漏输出并拉低**——TXD 与 RXD 短接，RXD 因此被拉低，接收器在
//! 预期时间内识别不到停止位即置 `ISR.FE`（RM 15.3.5）。松开（开漏
//! 释放）后由 PA10 的内部上拉把 RXD 拉回高电平。
//!
//! 覆盖的审阅清单条目：A3（帧错误注入与 `Err(Frame)`）。
//!
//! 板测状态：**未板测**，待上板确认「帧错误后 `SBUF` 的实际字节」
//! 与「`ISR.FE` 的置位时机」（RM 15.3.5 未声明帧错误时接收的数据
//! 是否有效）。

#![no_std]
#![no_main]

use core::sync::atomic::{AtomicU8, Ordering};

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::delay::Delay;

use hc32_ddl_hal::gpio::{Drive, Level, Output, OutputOpenDrain};
use hc32_ddl_hal::lpuart::{Config, Error, Lpuart, Lpuart0};
use hc32_ddl_hal::peripherals::{PA10, PA11};
use hc32_ddl_hal::{Config as HalConfig, clock, pac};

/// 帧错误后 `SBUF` 里的实际字节（供调试器查看，LED 上也会显示）。
static FRAME_BYTE: AtomicU8 = AtomicU8::new(0);

/// 波特率。
const BAUDRATE: u32 = 115_200;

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

    // 注入前先确认回环通路正常。实例一直保留到帧错误检查结束：
    // 重建实例会重新配置 PA11（把引脚复用改回 LPUART0_TXD），
    // 那会立刻解除 break。
    let mut uart = new_lpuart0();
    uart.blocking_write(0x3C).expect("正常帧发送失败");
    let got = uart.blocking_read().expect("正常帧接收失败");
    assert_eq!(got, 0x3C, "回环通路应正常");

    // 注入 break：把 TXD 脚改成开漏输出并拉低。
    // safety: `Lpuart::new` 已释放 PA11 的单例持有，这里重新取得后
    // 即为唯一持有者；本例程此刻不再用 LPUART0 发送。
    let mut break_pin = OutputOpenDrain::new(unsafe { PA11::steal() }, Level::Low, Drive::High);

    // 等帧错误标志置位（RM 15.3.5：未在预期时间内识别出停止位）。
    let mut waited = 0u32;
    while !pac::LPUART0.isr().read().fe() {
        delay.delay_ms(1);
        waited += 1;
        assert!(waited < 50, "5 秒内未出现帧错误，RXD 未被有效拉低");
    }
    assert!(pac::LPUART0.isr().read().fe(), "ISR.FE 应置位");

    // 阻塞读应报帧错误（RM 15.4.2 步骤 9~11）。
    match uart.blocking_read() {
        Err(Error::Frame) => {}
        Err(other) => panic!("阻塞读应返回 Err(Frame)，实际 {other:?}"),
        Ok(byte) => panic!("阻塞读应返回 Err(Frame)，实际读出字节 {byte:#04x}"),
    }

    // `ICR` 写 0 清除（RM 15.5.7）：帧错误标志应已被清掉。
    assert!(
        !pac::LPUART0.isr().read().fe(),
        "阻塞读返回 Err(Frame) 后 ISR.FE 应被清除"
    );

    // 记录帧错误后 `SBUF` 里的实际字节：接收缓存保持该帧直到下一帧
    // 的停止位到达（RM 15.3.8），因此可以反复读出同一个值。
    let byte_a = pac::LPUART0.sbuf().read().data();
    let byte_b = pac::LPUART0.sbuf().read().data();
    assert_eq!(byte_a, byte_b, "SBUF 应保持同一个接收字节");
    FRAME_BYTE.store(byte_a, Ordering::Relaxed);

    // 释放 break：开漏输出释放后由 PA10 的内部上拉把 RXD 拉回高电平。
    break_pin.set_high();
    drop(break_pin);
    // 等接收器把 break 期间的那一帧走完（放开后线上出现的是一次
    // 电平上升，不会产生新的起始位）。
    delay.delay_ms(5);
    drop(uart);

    // 恢复后链路应重新可用：重建 LPUART0（顺带把 PA11 配回 LPUART0_TXD）。
    {
        let mut uart = new_lpuart0();
        uart.blocking_write(0x3C).expect("恢复后发送失败");
        let got = uart.blocking_read().expect("恢复后接收失败");
        assert_eq!(got, 0x3C, "帧错误后链路应能恢复");
    }

    // 全部断言通过：用 LED 显示帧错误后的 `SBUF` 字节。
    led.set_high();
    show_byte(&mut led, &mut delay, byte_a);
    loop {
        delay.delay_ms(500);
    }
}

/// 新建一个 LPUART0 实例（TX = PA11，RX = PA10）。
fn new_lpuart0() -> Lpuart<'static, Lpuart0> {
    // safety: 单线程例程，上一个实例已析构，同名单例没有第二个持有者。
    Lpuart::new(
        unsafe { Lpuart0::steal() },
        unsafe { PA11::steal() },
        unsafe { PA10::steal() },
        Config {
            baudrate: BAUDRATE,
            ..Config::default()
        },
    )
    .expect("LPUART0 应能配置")
}

/// 用 LED 显示一个字节：先闪 3 次作起始标记，再按低位在前显示 8 位。
///
/// 每一位先亮 200 ms 作分隔，随后位为 1 时保持点亮 400 ms、
/// 位为 0 时保持熄灭 400 ms。
fn show_byte(led: &mut Output<'_>, delay: &mut Delay, byte: u8) {
    for _ in 0..3 {
        led.set_low();
        delay.delay_ms(200);
        led.set_high();
        delay.delay_ms(200);
    }
    for bit in 0..8 {
        led.set_low();
        delay.delay_ms(200);
        if byte & (1 << bit) != 0 {
            led.set_low();
            delay.delay_ms(400);
        } else {
            led.set_high();
            delay.delay_ms(400);
        }
    }
    led.set_high();
}
