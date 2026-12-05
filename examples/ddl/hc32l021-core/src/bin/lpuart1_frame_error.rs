//! LPUART1 帧错误注入（调试器 CDC 串口版）：RXD 被拉低产生 break，
//! 验证 `ISR.FE` 与 `Err(Frame)`。
//!
//! 例程所需接线与 `lpuart1_echo` 相同：PA01（第 2 脚，LPUART1_TXD）→
//! 调试器串口 RX；调试器串口 TX → PA02（第 3 脚，LPUART1_RXD）。
//! PA02 的内部上拉由驱动默认打开（RM 15.4.2 步骤 1）。
//!
//! 本例程没有板上回环线，break 采用**双向注入**——
//!
//! 1. 先经主机代理回环一帧 0x3C，确认链路正常；
//! 2. 芯片把 **PA01 改配成 GPIO 开漏输出并拉低**，调试器串口的 RX
//!    上出现 break（长时间低电平），主机代理检测到后**回敬一次
//!    短 break**（拉低自己的 TX，即 PA02）；
//! 3. PA02 被拉低，接收器在预期时间内识别不到停止位即置 `ISR.FE`
//!    （RM 15.3.5）。主机释放 break 后由 PA02 的内部上拉把 RXD
//!    拉回高电平。
//!
//! 预期现象：LED（PA12，第 20 脚，低电平点亮）在测试期间点亮；
//! 全部断言通过后，LED 用「分隔闪 + 8 位二进制」显示帧错误后
//! `SBUF` 里的实际字节（低字节在前），随后熄灭。任何断言失败时
//! 程序停机，LED 保持点亮。
//!
//! 覆盖的审阅清单条目：A3（帧错误注入与 `Err(Frame)`）。

#![no_std]
#![no_main]

use core::sync::atomic::{AtomicU8, Ordering};

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::delay::Delay;

use hc32_ddl_hal::gpio::{Drive, Level, Output, OutputOpenDrain};
use hc32_ddl_hal::lpuart::{Config, Error, Lpuart, Lpuart1};
use hc32_ddl_hal::peripherals::{PA01, PA02};
use hc32_ddl_hal::{Config as HalConfig, clock, pac};

/// 帧错误后 `SBUF` 里的实际字节（供调试器查看，LED 上也会显示）。
///
/// `no_mangle` 保住符号名：本例程不读它，没有导出名的话 LTO 会把
/// 这个 static 连同赋值一起删掉，SWD 就查不到了。
#[unsafe(no_mangle)]
static FRAME_BYTE: AtomicU8 = AtomicU8::new(0);

/// 波特率。
const BAUDRATE: u32 = 115_200;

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

    // 注入前先确认经主机代理的链路正常。实例一直保留到帧错误检查
    // 结束：重建实例会重新配置 PA01（把引脚复用改回 LPUART1_TXD），
    // 那会立刻解除 break。
    let mut uart = new_lpuart1();
    uart.blocking_write(0x3C).expect("正常帧发送失败");
    let got = uart.blocking_read().expect("正常帧接收失败");
    assert_eq!(got, 0x3C, "链路应正常");

    // 注入 break：把 TXD 脚改成开漏输出并拉低。主机代理看到 PA01
    // 上的 break 后会回敬一次短 break，把 PA02 拉低。
    // safety: `Lpuart::new` 已释放 PA01 的单例持有，这里重新取得后
    // 即为唯一持有者；本例程此刻不再用 LPUART1 发送。
    let mut break_pin = OutputOpenDrain::new(unsafe { PA01::steal() }, Level::Low, Drive::High);

    // 等帧错误标志置位（RM 15.3.5：未在预期时间内识别出停止位）。
    // 主机代理在回环完 0x3C 后立即注入约 3 ms 的 break，经 USB
    // 约 1 ms 内上线；FE 在 break 上线后约一帧（87 µs）内置位，
    // 100 ms 的上限留足余量。
    let mut waited = 0u32;
    while !pac::LPUART1.isr().read().fe() {
        delay.delay_ms(1);
        waited += 1;
        assert!(waited < 100, "100 ms 内未出现帧错误，PA02 未被有效拉低");
    }
    assert!(pac::LPUART1.isr().read().fe(), "ISR.FE 应置位");

    // 阻塞读应报帧错误（RM 15.4.2 步骤 9~11）。
    match uart.blocking_read() {
        Err(Error::Frame) => {}
        Err(other) => panic!("阻塞读应返回 Err(Frame)，实际 {other:?}"),
        Ok(byte) => panic!("阻塞读应返回 Err(Frame)，实际读出字节 {byte:#04x}"),
    }

    // `ICR` 写 0 清除（RM 15.5.7）：帧错误标志应已被清掉。
    assert!(
        !pac::LPUART1.isr().read().fe(),
        "阻塞读返回 Err(Frame) 后 ISR.FE 应被清除"
    );

    // 记录帧错误后 `SBUF` 里的实际字节：接收缓存保持该帧直到下一帧
    // 的停止位到达（RM 15.3.8），因此可以反复读出同一个值。
    let byte_a = pac::LPUART1.sbuf().read().data();
    let byte_b = pac::LPUART1.sbuf().read().data();
    assert_eq!(byte_a, byte_b, "SBUF 应保持同一个接收字节");
    FRAME_BYTE.store(byte_a, Ordering::Relaxed);

    // 释放 break：开漏输出释放后由 PA02 的内部上拉把 RXD 拉回高电平
    // （主机的 break 此时早已结束）。
    break_pin.set_high();
    drop(break_pin);
    // 等两件事：接收器把 break 期间的那一帧走完（放开后线上出现的
    // 是一次电平上升，不会产生新的起始位）；主机代理把自己串口从
    // 模拟 break 的低波特率恢复回 115384 并稳定下来——板上短接回环
    // 时 5 ms 足够，走 CDC 时取 50 ms。
    delay.delay_ms(50);
    drop(uart);

    // 恢复后链路应重新可用：重建 LPUART1（顺带把 PA01 配回 LPUART1_TXD）。
    {
        let mut uart = new_lpuart1();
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

/// 新建一个 LPUART1 实例（TX = PA01，RX = PA02）。
fn new_lpuart1() -> Lpuart<'static, Lpuart1> {
    // safety: 单线程例程，上一个实例已析构，同名单例没有第二个持有者。
    Lpuart::new(
        unsafe { Lpuart1::steal() },
        unsafe { PA01::steal() },
        unsafe { PA02::steal() },
        Config {
            baudrate: BAUDRATE,
            ..Config::default()
        },
    )
    .expect("LPUART1 应能配置")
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
