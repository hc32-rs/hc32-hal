//! GPIO 寄存器后端：DDL v3_2 布局（HC32L021 的 `GPIOA` 实例）。
//!
//! 本系列只有 PA00~PA15 十六个数字通用 IO，寄存器基址 0x4002_0C00
//! （RM 7.5.2 寄存器表）。GPIOB（`gpio/ddl_v1`，基址 0x4002_0C40）只有
//! PB00 一个引脚且与 RESETB 复用：RM 7.3.1 说明栏写明「PB00 固定为数字
//! 输入上拉状态」，寄存器表也只给出 PBIN 与四个中断使能/状态寄存器，没有
//! PBDIR/PBOUT/PBADS/PBBSET/PBBCLR/PBPU/PBOD，因此本后端只服务 PA
//! 端口，[`PinId::port`] 必须为 0。GPIOAUX（`gpioaux/ddl_v1_3`，与
//! GPIOA 同基址）只承载端口辅助配置：HSI2C 电平选择与红外极性（CTRL1，
//! RM 7.3.8）、TCLK 选择与分频（CTRL2）、CTIM/ATIM3 的 ETR 与捕获输入
//! 选择（TIMES/TIMCPS）、端口输入滤波（FLTCFG，RM 7.3.6）；本系列没有
//! MCO 输出。普通数字 GPIO 不依赖，本后端不访问。
//!
//! 寄存器语义（RM 7.3.1/7.5.2）：
//!
//! - `PINxx_SEL.SEL`：3 位复用选择，0 = GPIO 功能，1~7 = AF1~AF7
//!   （RM 7.5.4.1；DS Rev1.20 表 3-2 端口复用表）；
//! - `ADS.PINxx`：1 = 模拟端口、0 = 数字端口（RM 7.5.2.4）。复位值
//!   0x0000_93FF，即 PA00~PA09、PA12、PA15 为模拟，PA10/PA11/PA13/
//!   PA14 为数字；作数字输出前必须清对应位；
//! - `DIR.PINxx`：1 = 输入、0 = 输出（RM 7.5.2.1，复位值 0x0000_FFFF
//!   全输入）；
//! - `PU.PINxx`：1 = 内部上拉使能（RM 7.5.2.8，复位值 0x0000_6C00）；
//! - `OD.PINxx`：1 = 开漏、0 = 推挽（RM 7.5.2.9，复位值 0）；
//! - 写路径用位置位/位清零寄存器 `BSET`/`BCLR`（只写，写 1 生效、写 0
//!   无影响，RM 7.5.2.5/7.5.2.6），整字只写目标引脚掩码，不对 `OUT` 做
//!   读-改-写；
//! - 输入电平读 `IN`（RM 7.5.2.2），输出锁存读回 `OUT`（RM 7.5.2.3）。
//!
//! **与 v2/v3_3/v3_1 的两处能力差异**（本布局没有对应寄存器）：
//!
//! - 没有驱动能力寄存器（无 `PxDR`/`GPIO_DRIVER`），[`set_dr`] 是空
//!   操作：器件只有一档驱动能力，公共 API 的 `Drive` 参数在本布局上
//!   不产生任何寄存器效果；
//! - 没有下拉寄存器（只有 `PU`），[`set_pull`] 收到 `Pull::Down` 时
//!   panic——静默退化为浮空输入会让调用方以为引脚被下拉，属于会误导
//!   硬件接线的错误，宁可立刻失败。

use super::{PinId, Pull};
use crate::pac;
use pac::gpio_ddl_v3_2::Gpio;

/// `port` → GPIO 实例。本布局只适配 PA 端口（port 0）。
#[inline(always)]
fn gpio(port: u8) -> Gpio {
    match port {
        0 => pac::GPIOA,
        _ => unreachable!("GPIO v3_2 后端只有 PA 端口"),
    }
}

/// 打开 GPIO 外设时钟门控，幂等。
///
/// 本布局全部端口汇集在 GPIOA/GPIOB 两个实例内、共用
/// `PERI_CLKEN0.GPIO` 一个门控位（RM 6.6.9 位 28，复位为关；关闭时对
/// GPIO 寄存器的写入不生效），经当前型号的系统控制器打开。
pub(crate) fn enable_port(port: u8) {
    // 仍按端口号断言，让误用 PB 端口的调用尽早暴露。
    let _ = gpio(port);
    crate::clock::enable_gpio();
}

/// 数模选择位（`ADS.PINxx`）：`true` = 模拟（RM 7.5.2.4）。
#[inline(always)]
pub(crate) fn set_ads(n: PinId, analog: bool) {
    let g = gpio(n.port);
    match n.pin {
        0 => g.ads().modify(|w| w.set_pin00(analog)),
        1 => g.ads().modify(|w| w.set_pin01(analog)),
        2 => g.ads().modify(|w| w.set_pin02(analog)),
        3 => g.ads().modify(|w| w.set_pin03(analog)),
        4 => g.ads().modify(|w| w.set_pin04(analog)),
        5 => g.ads().modify(|w| w.set_pin05(analog)),
        6 => g.ads().modify(|w| w.set_pin06(analog)),
        7 => g.ads().modify(|w| w.set_pin07(analog)),
        8 => g.ads().modify(|w| w.set_pin08(analog)),
        9 => g.ads().modify(|w| w.set_pin09(analog)),
        10 => g.ads().modify(|w| w.set_pin10(analog)),
        11 => g.ads().modify(|w| w.set_pin11(analog)),
        12 => g.ads().modify(|w| w.set_pin12(analog)),
        13 => g.ads().modify(|w| w.set_pin13(analog)),
        14 => g.ads().modify(|w| w.set_pin14(analog)),
        15 => g.ads().modify(|w| w.set_pin15(analog)),
        _ => unreachable!("GPIO v3_2 后端无此位号"),
    }
}

/// 方向位（`DIR.PINxx`）：`true` = 输入、`false` = 输出（RM 7.5.2.1）。
///
/// 复位值全输入；输出使能前应先写好输出锁存（公共 `Output::new` 的
/// OUT → DIR 次序）。
#[inline(always)]
pub(crate) fn set_dir(n: PinId, input: bool) {
    let g = gpio(n.port);
    match n.pin {
        0 => g.dir().modify(|w| w.set_pin00(input)),
        1 => g.dir().modify(|w| w.set_pin01(input)),
        2 => g.dir().modify(|w| w.set_pin02(input)),
        3 => g.dir().modify(|w| w.set_pin03(input)),
        4 => g.dir().modify(|w| w.set_pin04(input)),
        5 => g.dir().modify(|w| w.set_pin05(input)),
        6 => g.dir().modify(|w| w.set_pin06(input)),
        7 => g.dir().modify(|w| w.set_pin07(input)),
        8 => g.dir().modify(|w| w.set_pin08(input)),
        9 => g.dir().modify(|w| w.set_pin09(input)),
        10 => g.dir().modify(|w| w.set_pin10(input)),
        11 => g.dir().modify(|w| w.set_pin11(input)),
        12 => g.dir().modify(|w| w.set_pin12(input)),
        13 => g.dir().modify(|w| w.set_pin13(input)),
        14 => g.dir().modify(|w| w.set_pin14(input)),
        15 => g.dir().modify(|w| w.set_pin15(input)),
        _ => unreachable!("GPIO v3_2 后端无此位号"),
    }
}

/// 开漏使能位（`OD.PINxx`）：`true` = 开漏（RM 7.5.2.9）。
#[inline(always)]
pub(crate) fn set_od(n: PinId, enable: bool) {
    let g = gpio(n.port);
    match n.pin {
        0 => g.od().modify(|w| w.set_pin00(enable)),
        1 => g.od().modify(|w| w.set_pin01(enable)),
        2 => g.od().modify(|w| w.set_pin02(enable)),
        3 => g.od().modify(|w| w.set_pin03(enable)),
        4 => g.od().modify(|w| w.set_pin04(enable)),
        5 => g.od().modify(|w| w.set_pin05(enable)),
        6 => g.od().modify(|w| w.set_pin06(enable)),
        7 => g.od().modify(|w| w.set_pin07(enable)),
        8 => g.od().modify(|w| w.set_pin08(enable)),
        9 => g.od().modify(|w| w.set_pin09(enable)),
        10 => g.od().modify(|w| w.set_pin10(enable)),
        11 => g.od().modify(|w| w.set_pin11(enable)),
        12 => g.od().modify(|w| w.set_pin12(enable)),
        13 => g.od().modify(|w| w.set_pin13(enable)),
        14 => g.od().modify(|w| w.set_pin14(enable)),
        15 => g.od().modify(|w| w.set_pin15(enable)),
        _ => unreachable!("GPIO v3_2 后端无此位号"),
    }
}

/// 驱动能力选择：本布局没有驱动能力寄存器，空操作。
///
/// HC32L021 的 GPIO 只有一档驱动能力（RM 7.3.1 未列出驱动能力选择，
/// 寄存器表也没有 `PxDR`），公共 API 的 `Drive` 参数在本布局上不产生
/// 任何寄存器效果。
#[inline(always)]
pub(crate) fn set_dr(_n: PinId, _low_drive: bool) {}

/// 内部上拉配置（`PU.PINxx`，RM 7.5.2.8），单次读-改-写写入目标态。
///
/// `Pull::None` 清 PU 位，`Pull::Up` 置 PU 位。本布局**没有下拉寄存器**，
/// `Pull::Down` 直接 panic：退化为浮空输入会让调用方误以为引脚被下拉。
#[inline(always)]
pub(crate) fn set_pull(n: PinId, pull: Pull) {
    let up = match pull {
        Pull::None => false,
        Pull::Up => true,
        Pull::Down => panic!(
            "hc32-ddl-hal: HC32L021 的 GPIO 没有下拉寄存器（RM 7.5.2 只有 PxPU），\
             Pull::Down 不可用；需要下拉请外接电阻"
        ),
    };
    let g = gpio(n.port);
    match n.pin {
        0 => g.pu().modify(|w| w.set_pin00(up)),
        1 => g.pu().modify(|w| w.set_pin01(up)),
        2 => g.pu().modify(|w| w.set_pin02(up)),
        3 => g.pu().modify(|w| w.set_pin03(up)),
        4 => g.pu().modify(|w| w.set_pin04(up)),
        5 => g.pu().modify(|w| w.set_pin05(up)),
        6 => g.pu().modify(|w| w.set_pin06(up)),
        7 => g.pu().modify(|w| w.set_pin07(up)),
        8 => g.pu().modify(|w| w.set_pin08(up)),
        9 => g.pu().modify(|w| w.set_pin09(up)),
        10 => g.pu().modify(|w| w.set_pin10(up)),
        11 => g.pu().modify(|w| w.set_pin11(up)),
        12 => g.pu().modify(|w| w.set_pin12(up)),
        13 => g.pu().modify(|w| w.set_pin13(up)),
        14 => g.pu().modify(|w| w.set_pin14(up)),
        15 => g.pu().modify(|w| w.set_pin15(up)),
        _ => unreachable!("GPIO v3_2 后端无此位号"),
    }
}

/// 复用功能选择（`PINxx_SEL.SEL`，3 位，RM 7.5.4.1）。
///
/// `func` 为复用编号：0 = GPIO 功能，1~7 = AF1~AF7（DS Rev1.20 表 3-2
/// 端口复用表）。
/// 复位值全 0（GPIO 功能）。
#[inline(always)]
pub(crate) fn set_sel(n: PinId, func: u8) {
    debug_assert!(func <= 7, "HC32L021 复用编号为 AF1~AF7（RM 7.5.4.1）");
    let g = gpio(n.port);
    match n.pin {
        0 => g.pin00_sel().modify(|w| w.set_sel(func)),
        1 => g.pin01_sel().modify(|w| w.set_sel(func)),
        2 => g.pin02_sel().modify(|w| w.set_sel(func)),
        3 => g.pin03_sel().modify(|w| w.set_sel(func)),
        4 => g.pin04_sel().modify(|w| w.set_sel(func)),
        5 => g.pin05_sel().modify(|w| w.set_sel(func)),
        6 => g.pin06_sel().modify(|w| w.set_sel(func)),
        7 => g.pin07_sel().modify(|w| w.set_sel(func)),
        8 => g.pin08_sel().modify(|w| w.set_sel(func)),
        9 => g.pin09_sel().modify(|w| w.set_sel(func)),
        10 => g.pin10_sel().modify(|w| w.set_sel(func)),
        11 => g.pin11_sel().modify(|w| w.set_sel(func)),
        12 => g.pin12_sel().modify(|w| w.set_sel(func)),
        13 => g.pin13_sel().modify(|w| w.set_sel(func)),
        14 => g.pin14_sel().modify(|w| w.set_sel(func)),
        15 => g.pin15_sel().modify(|w| w.set_sel(func)),
        _ => unreachable!("GPIO v3_2 后端无此位号"),
    }
}

/// 输出锁存置位（`BSET.PINxx` 写 1，RM 7.5.2.5）。
///
/// `write` 从全 0 起写：整字只含目标引脚掩码，符合"写 1 置位、写 0 无
/// 影响"的语义，不触碰同端口其他引脚的锁存。
#[inline(always)]
pub(crate) fn set_out_high(n: PinId) {
    let g = gpio(n.port);
    match n.pin {
        0 => g.bset().write(|w| w.set_pin00(true)),
        1 => g.bset().write(|w| w.set_pin01(true)),
        2 => g.bset().write(|w| w.set_pin02(true)),
        3 => g.bset().write(|w| w.set_pin03(true)),
        4 => g.bset().write(|w| w.set_pin04(true)),
        5 => g.bset().write(|w| w.set_pin05(true)),
        6 => g.bset().write(|w| w.set_pin06(true)),
        7 => g.bset().write(|w| w.set_pin07(true)),
        8 => g.bset().write(|w| w.set_pin08(true)),
        9 => g.bset().write(|w| w.set_pin09(true)),
        10 => g.bset().write(|w| w.set_pin10(true)),
        11 => g.bset().write(|w| w.set_pin11(true)),
        12 => g.bset().write(|w| w.set_pin12(true)),
        13 => g.bset().write(|w| w.set_pin13(true)),
        14 => g.bset().write(|w| w.set_pin14(true)),
        15 => g.bset().write(|w| w.set_pin15(true)),
        _ => unreachable!("GPIO v3_2 后端无此位号"),
    }
}

/// 输出锁存清零（`BCLR.PINxx` 写 1，RM 7.5.2.6）。
#[inline(always)]
pub(crate) fn set_out_low(n: PinId) {
    let g = gpio(n.port);
    match n.pin {
        0 => g.bclr().write(|w| w.set_pin00(true)),
        1 => g.bclr().write(|w| w.set_pin01(true)),
        2 => g.bclr().write(|w| w.set_pin02(true)),
        3 => g.bclr().write(|w| w.set_pin03(true)),
        4 => g.bclr().write(|w| w.set_pin04(true)),
        5 => g.bclr().write(|w| w.set_pin05(true)),
        6 => g.bclr().write(|w| w.set_pin06(true)),
        7 => g.bclr().write(|w| w.set_pin07(true)),
        8 => g.bclr().write(|w| w.set_pin08(true)),
        9 => g.bclr().write(|w| w.set_pin09(true)),
        10 => g.bclr().write(|w| w.set_pin10(true)),
        11 => g.bclr().write(|w| w.set_pin11(true)),
        12 => g.bclr().write(|w| w.set_pin12(true)),
        13 => g.bclr().write(|w| w.set_pin13(true)),
        14 => g.bclr().write(|w| w.set_pin14(true)),
        15 => g.bclr().write(|w| w.set_pin15(true)),
        _ => unreachable!("GPIO v3_2 后端无此位号"),
    }
}

/// 输出锁存位写入：`true` = 高。
#[inline(always)]
pub(crate) fn set_out(n: PinId, high: bool) {
    if high {
        set_out_high(n);
    } else {
        set_out_low(n);
    }
}

/// 输出锁存位（`OUT.PINxx`）读取：`true` = 高（RM 7.5.2.3）。
///
/// 单引脚置位/清零走 BSET/BCLR（见 [`set_out_high`]/[`set_out_low`]），
/// 电平状态仍从 OUT 锁存读取。
#[inline(always)]
pub(crate) fn read_out(n: PinId) -> bool {
    let g = gpio(n.port);
    match n.pin {
        0 => g.out().read().pin00(),
        1 => g.out().read().pin01(),
        2 => g.out().read().pin02(),
        3 => g.out().read().pin03(),
        4 => g.out().read().pin04(),
        5 => g.out().read().pin05(),
        6 => g.out().read().pin06(),
        7 => g.out().read().pin07(),
        8 => g.out().read().pin08(),
        9 => g.out().read().pin09(),
        10 => g.out().read().pin10(),
        11 => g.out().read().pin11(),
        12 => g.out().read().pin12(),
        13 => g.out().read().pin13(),
        14 => g.out().read().pin14(),
        15 => g.out().read().pin15(),
        _ => unreachable!("GPIO v3_2 后端无此位号"),
    }
}

/// 输入电平位（`IN.PINxx`）读取：`true` = 高（RM 7.5.2.2）。
#[inline(always)]
pub(crate) fn read_in(n: PinId) -> bool {
    let g = gpio(n.port);
    match n.pin {
        0 => g.in_().read().pin00(),
        1 => g.in_().read().pin01(),
        2 => g.in_().read().pin02(),
        3 => g.in_().read().pin03(),
        4 => g.in_().read().pin04(),
        5 => g.in_().read().pin05(),
        6 => g.in_().read().pin06(),
        7 => g.in_().read().pin07(),
        8 => g.in_().read().pin08(),
        9 => g.in_().read().pin09(),
        10 => g.in_().read().pin10(),
        11 => g.in_().read().pin11(),
        12 => g.in_().read().pin12(),
        13 => g.in_().read().pin13(),
        14 => g.in_().read().pin14(),
        15 => g.in_().read().pin15(),
        _ => unreachable!("GPIO v3_2 后端无此位号"),
    }
}

/// EXTH 外部有源时钟输入脚（PA11/EXTH_IN）配为数字 GPIO 输入。
///
/// RM 6.1.2.3：配置 EXTH_IN 引脚为 GPIO 输入，再置 `SYSCTRL1.EXTH_EN`。
/// 序列与 SDK `SYSCTRL_ClockSrcEnable` 的 EXTH 分支一致（ADS 清零 →
/// SEL 写 0 → DIR 置输入）。
pub(crate) fn setup_exth_pin() {
    let pin = PinId::new(0, 11);
    enable_port(pin.port);
    set_ads(pin, false);
    set_od(pin, false);
    set_pull(pin, Pull::None);
    set_dir(pin, true);
    set_sel(pin, 0);
}

/// XTL 引脚配置：晶振模式（PA06 = XTLO、PA07 = XTLI，两脚模拟端口）或
/// EXTL 外部有源时钟输入（PA07 数字输入）。
///
/// RM 6.2.3.1 步骤 1：接外部晶振时把 XTLI/XTLO 的 ADS 置 1；RM 6.1.2.4
/// 的 EXTL 路径只要求 EXTL_IN（PA07）为 GPIO 输入，SDK
/// `SYSCTRL_ClockSrcEnable` 的 EXTL 分支同样只配置 PA07。旁路模式下
/// PA06 保持复位默认的模拟态（`ADS` 复位值位 6 为 1），不额外触碰。
pub(crate) fn setup_xtl_pins(bypass: bool) {
    let xtli = PinId::new(0, 7);
    let xtlo = PinId::new(0, 6);
    enable_port(xtli.port);
    if bypass {
        set_ads(xtli, false);
        set_od(xtli, false);
        set_pull(xtli, Pull::None);
        set_dir(xtli, true);
        set_sel(xtli, 0);
    } else {
        // 两脚都配为模拟端口：数字输入缓冲断开，振荡器直接驱动管脚。
        set_sel(xtli, 0);
        set_dir(xtli, true);
        set_pull(xtli, Pull::None);
        set_od(xtli, false);
        set_ads(xtli, true);
        set_sel(xtlo, 0);
        set_dir(xtlo, true);
        set_pull(xtlo, Pull::None);
        set_od(xtlo, false);
        set_ads(xtlo, true);
    }
}
