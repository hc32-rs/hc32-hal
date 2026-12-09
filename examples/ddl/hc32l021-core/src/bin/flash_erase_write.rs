//! FLASH 末扇区擦写往返：擦除 → 三种位宽写入 → 回读比对 →
//! 保护位图与报警标志检查（无需外部接线）。
//!
//! 例程所需接线（HC32L021C8PB，TSSOP20）：**无需任何外部接线**，
//! 仅用板上 PA12（第 20 脚）的低电平点亮 LED 作指示（阳极接 VCC、
//! 阴极经限流电阻接 PA12，输出 0 亮、输出 1 灭）。
//!
//! 预期现象：LED 常亮表示测试进行中，全部检查通过后熄灭停机；任一
//! 步骤失败时 LED **先短闪 N 次（N = 失败步骤号，对应 `STEP` static
//! 的值）再常亮停机**，用示波器/目视数闪即可定位失败步骤，细节也可
//! 经 SWD 读 `STEP`。
//!
//! 检查内容（RM Rev1.20 第 4 章，对照 SDK
//! `example/flash/flash_erase_write`，同选扇区 127 = 0xFE00）：
//!
//! - 擦除：`erase_sector` 走 RM 4.3.1 步骤 1~8（OP=2 → SLOCK 解锁 →
//!   存储器映射写触发 → 等 BUSY），擦后整扇区应读回 0xFF；
//! - 编程：`write_u8`/`write_u16`/`write_u32` 对应 RM 4.3.3 的 Byte/
//!   Half-word/Word 三种写法，各自写后回读比对；对齐违例
//!   （`Misaligned`，RM 4.1 硬件为 Hard Fault）与越界
//!   （`AddressOutOfRange`）在触碰硬件前返回错误；
//! - trait 路径：embedded-storage `ReadNorFlash::read`（整扇区回读）、
//!   `NorFlash::write`（逐字节编程路径）与 `NorFlash::erase`
//!   （512 字节对齐检查 + 按扇区循环擦除）；
//! - 保护语义：驱动每个操作前自动全片解锁、完成后恢复全片加锁——
//!   擦写完成后 `protection()`（SLOCK0 位图）应回到 0（RM 4.4.6 复位
//!   值；SDK 例程由应用自行 `FLASH_LockUnlockSectors` 预解锁、
//!   `FLASH_LockAllSector` 收尾，HAL 驱动代劳）；两个报警标志
//!   （`IntFlag::PcAddress`/`Protected`，RM 4.2.3）应均未置位——若
//!   程序体积增长到 PC 落入扇区 127 会触发 PC 地址报警；
//! - 容量：`capacity()` 读 RM 23.3.3 容量寄存器，应返回 0x0001_0000
//!   （64 KiB，DS Rev1.20 各料号一致）。
//!
//! 时钟与保护前提：复位默认 RC48M 4 MHz 直接可擦写——L021 无擦写时序
//! 寄存器（时序硬件固定，没有 `Flash::configure_timing`）；HAL 的
//! `init` 有意不复现厂商 `SystemInit` 的 `FLASH_CR.RO = 1`（差异台账
//! `docs/sdk-doc-discrepancies/hc32l021.md`），复位态 RO=0 即可擦写。
//!
//! 注意：**不做全片擦除**——从 Flash 内执行全片擦除会被硬件禁止并擦
//! 去运行中的程序（RM 4.3.2），本例程只动末扇区。扇区 127 距代码段
//! （本例程 ELF < 32 KiB）远，可放心反复烧录擦写。
//!
//! 数值查看：`CAPACITY`/`INIT_SLOCK`（复位后 SLOCK0 位图，RM 4.4.6
//! 复位值 0，仅记录）/`LEVEL`（读保护等级，开发板正常为 0 =
//! Level0，仅记录）/`SLOCK_AFTER`（擦写收尾后的位图，应为 0）/
//! `FLAGS`（bit0 = PC 报警、bit1 = 保护报警，应为 0）/`STEP`
//! （当前步骤）/`PASS`（1 = 全部通过）经 SWD 可读。
//!
//! 板测状态：**未板测**，擦写往返与 `SLOCK_AFTER`/`FLAGS` 的零值
//! 断言待上板记录。

#![no_std]
#![no_main]

use core::sync::atomic::{AtomicU8, AtomicU32, Ordering};

use cortex_m_rt::entry;
use panic_halt as _;

use cortex_m::{Peripherals, delay::Delay};

use embedded_storage::nor_flash::{NorFlash, ReadNorFlash};

use hc32_ddl_hal::flash::{Error, Flash, IntFlag};
use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::{Config, clock};

/// 末扇区（Sector 127）起始地址：64 KiB 的最后 512 字节
/// （RM Rev1.20 4.1 表 4-1，0x0FE00~0x0FFFF），避开代码段。
const SECTOR_ADDR: u32 = 0x0000_FE00;
/// Sector 容量（字节，RM Rev1.20 4.1；与驱动 `flash::SECTOR_SIZE` 同值，
/// trait 常量 `NorFlash::ERASE_SIZE` 另有断言）。
const SECTOR_SIZE: u32 = 512;

/// `write_u8` 测试数据。
const U8_DATA: u8 = 0x5A;
/// `write_u16` 测试数据（写在 `SECTOR_ADDR + 0x10`）。
const U16_DATA: u16 = 0xABCD;
/// `write_u32` 测试数据（写在 `SECTOR_ADDR + 0x20`）。
const U32_DATA: u32 = 0x1234_5678;
/// trait `write` 逐字节路径的测试数据（写在 `SECTOR_ADDR + 0x30`）。
const TRAIT_BYTES: [u8; 4] = [0x11, 0x22, 0x33, 0x44];

/// 容量寄存器读值（期望 0x0001_0000，RM Rev1.20 23.3.3）。
#[unsafe(no_mangle)]
static CAPACITY: AtomicU32 = AtomicU32::new(0);
/// 复位后 SLOCK0 位图（RM 4.4.6 复位值 0，仅记录供 SWD 复核）。
#[unsafe(no_mangle)]
static INIT_SLOCK: AtomicU32 = AtomicU32::new(0);
/// 读保护等级 `FLASH_LOCK_ST`（开发板正常为 0 = Level0，仅记录）。
#[unsafe(no_mangle)]
static LEVEL: AtomicU8 = AtomicU8::new(0);
/// 擦写收尾后的 SLOCK0 位图（驱动应恢复全片加锁，期望 0）。
#[unsafe(no_mangle)]
static SLOCK_AFTER: AtomicU32 = AtomicU32::new(0);
/// 收尾报警标志位图：bit0 = PC 地址报警、bit1 = 保护报警（期望 0）。
#[unsafe(no_mangle)]
static FLAGS: AtomicU8 = AtomicU8::new(0);
/// 当前步骤号（1~10；失败短闪次数与其相同）。
#[unsafe(no_mangle)]
static STEP: AtomicU8 = AtomicU8::new(0);
/// 1 = 全部检查通过。
#[unsafe(no_mangle)]
static PASS: AtomicU8 = AtomicU8::new(0);

/// 构造整扇区的期望内容：擦除态为全 0xFF（RM Rev1.20 4.3.1），写入后
/// 在 0x00/0x10/0x20/0x30 四处叠加三位宽与 trait 写的测试数据。
fn sector_expect(programmed: bool) -> [u8; 512] {
    let mut expect = [0xFFu8; 512];
    if programmed {
        expect[0x00] = U8_DATA;
        expect[0x10..0x12].copy_from_slice(&U16_DATA.to_le_bytes());
        expect[0x20..0x24].copy_from_slice(&U32_DATA.to_le_bytes());
        expect[0x30..0x34].copy_from_slice(&TRAIT_BYTES);
    }
    expect
}

/// 失败收尾：LED 短闪 `step` 次（间隔 300 ms）后常亮停机。闪的次数
/// 即失败步骤号，与 `STEP` static 一致。
fn fail_step(led: &mut Output<'_>, delay: &mut Delay, step: u8) -> ! {
    for _ in 0..step {
        led.set_low();
        delay.delay_ms(150);
        led.set_high();
        delay.delay_ms(150);
    }
    led.set_low();
    loop {
        delay.delay_ms(500);
    }
}

#[entry]
fn main() -> ! {
    // 默认时钟路径：RC48M 4 MHz、不分频（RM 6.6.2 SYSCTRL0 复位值）。
    // L021 的 FLASH 无擦写时序寄存器，4 MHz 复位默认即可擦写。
    let p = hc32_ddl_hal::init(Config::default());
    debug_assert_eq!(clock::clocks().hclk.0, 4_000_000);

    let mut delay = Delay::new(Peripherals::take().unwrap().SYST, clock::clocks().hclk.0);
    // 低电平点亮：初始输出高电平 = LED 熄灭，进入测试即常亮。
    let mut led = Output::new(p.PA12, Level::High, Drive::High);
    led.set_low();

    // 单例外设：整个程序只有这一份 FLASH 实例在用。
    let mut flash = unsafe { Flash::steal() };

    // 容量与保护现状记录（RM 23.3.3 / 4.4.6 / 4.4.7）。
    CAPACITY.store(flash.capacity(), Ordering::Relaxed);
    INIT_SLOCK.store(flash.protection(), Ordering::Relaxed);
    LEVEL.store(flash.protect_level(), Ordering::Relaxed);
    assert_eq!(
        flash.capacity(),
        0x0001_0000,
        "容量寄存器应报 64 KiB（RM 23.3.3 FLASHSIZE = 0x00010000）"
    );
    assert_eq!(<Flash as ReadNorFlash>::READ_SIZE, 1);
    assert_eq!(<Flash as NorFlash>::WRITE_SIZE, 1);
    assert_eq!(<Flash as NorFlash>::ERASE_SIZE, SECTOR_SIZE as usize);

    // 清两个报警标志（ICLR 写 0 清除、写 1 无效，RM 4.4.4；上电残留
    // 标志一并清掉），随后的检查以「未置位」为基线。
    flash.clear_flag(IntFlag::PcAddress);
    flash.clear_flag(IntFlag::Protected);

    // 步骤 1：擦除末扇区（RM 4.3.1；驱动自动全片解锁 + OP=2 + 触发 +
    // 等 BUSY + 收尾恢复加锁）。
    STEP.store(1, Ordering::Relaxed);
    if flash.erase_sector(SECTOR_ADDR) != Ok(()) {
        fail_step(&mut led, &mut delay, 1);
    }

    // 步骤 2：擦除结果应为全 0xFF（RM 4.3.1），整扇区经 trait 读回。
    STEP.store(2, Ordering::Relaxed);
    let mut buf = [0u8; 512];
    if flash.read(SECTOR_ADDR, &mut buf) != Ok(()) {
        fail_step(&mut led, &mut delay, 2);
    }
    if buf != sector_expect(false) {
        fail_step(&mut led, &mut delay, 2);
    }

    // 步骤 3~5：三种位宽写入并回读（RM 4.3.3 Byte/Half-word/Word；
    // 小端存放）。目标地址互不重叠，均处于擦除后的 0xFF 状态——驱动
    // 不检查「只能 1 写成 0」的前提（先擦后写由调用方保证）。
    STEP.store(3, Ordering::Relaxed);
    let ok3 = flash.write_u8(SECTOR_ADDR, U8_DATA) == Ok(())
        && flash.read(SECTOR_ADDR, &mut buf[..1]) == Ok(())
        && buf[0] == U8_DATA;
    if !ok3 {
        fail_step(&mut led, &mut delay, 3);
    }
    STEP.store(4, Ordering::Relaxed);
    let ok4 = flash.write_u16(SECTOR_ADDR + 0x10, U16_DATA) == Ok(())
        && flash.read(SECTOR_ADDR + 0x10, &mut buf[..2]) == Ok(())
        && u16::from_le_bytes([buf[0], buf[1]]) == U16_DATA;
    if !ok4 {
        fail_step(&mut led, &mut delay, 4);
    }
    STEP.store(5, Ordering::Relaxed);
    let ok5 = flash.write_u32(SECTOR_ADDR + 0x20, U32_DATA) == Ok(())
        && flash.read(SECTOR_ADDR + 0x20, &mut buf[..4]) == Ok(())
        && u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) == U32_DATA;
    if !ok5 {
        fail_step(&mut led, &mut delay, 5);
    }

    // 步骤 6：错误路径不得触碰硬件——半字 2 对齐、字 4 对齐违例返回
    // `Misaligned`（RM 4.1 硬件行为是 Hard Fault），越界返回
    // `AddressOutOfRange`（错误在 prepare_op 之前返回）。
    STEP.store(6, Ordering::Relaxed);
    let ok6 = flash.write_u16(SECTOR_ADDR + 0x01, 0xBEEF) == Err(Error::Misaligned)
        && flash.write_u32(SECTOR_ADDR + 0x02, 0xDEAD_BEEF) == Err(Error::Misaligned)
        && flash.write_u8(flash.capacity(), 0x00) == Err(Error::AddressOutOfRange);
    if !ok6 {
        fail_step(&mut led, &mut delay, 6);
    }

    // 步骤 7：trait `write` 逐字节编程路径（每字节走完整擦写序列）。
    STEP.store(7, Ordering::Relaxed);
    let ok7 = flash.write(SECTOR_ADDR + 0x30, &TRAIT_BYTES) == Ok(())
        && flash.read(SECTOR_ADDR + 0x30, &mut buf[..4]) == Ok(())
        && buf[..4] == TRAIT_BYTES;
    if !ok7 {
        fail_step(&mut led, &mut delay, 7);
    }

    // 步骤 8：整扇区组合回读——四处测试数据 + 其余保持 0xFF。
    STEP.store(8, Ordering::Relaxed);
    if flash.read(SECTOR_ADDR, &mut buf) != Ok(()) {
        fail_step(&mut led, &mut delay, 8);
    }
    if buf != sector_expect(true) {
        fail_step(&mut led, &mut delay, 8);
    }

    // 步骤 9：收尾状态——驱动应恢复全片加锁（SLOCK0 = 0，RM 4.4.6
    // 复位值），两个报警标志均未置位（RM 4.2.3；PC 落入扇区 127 或
    // SLOCK/RO 保护拒绝时才会置位）。
    STEP.store(9, Ordering::Relaxed);
    let slock = flash.protection();
    SLOCK_AFTER.store(slock, Ordering::Relaxed);
    let flags =
        u8::from(flash.flag(IntFlag::PcAddress)) | (u8::from(flash.flag(IntFlag::Protected)) << 1);
    FLAGS.store(flags, Ordering::Relaxed);
    if slock != 0 || flags != 0 {
        fail_step(&mut led, &mut delay, 9);
    }

    // 步骤 10：trait `erase`——512 字节对齐检查（Misaligned/越界）+
    // 按扇区循环擦除，擦后整扇区回到全 0xFF。
    STEP.store(10, Ordering::Relaxed);
    let ok10 = flash.erase(SECTOR_ADDR + 1, SECTOR_ADDR + SECTOR_SIZE) == Err(Error::Misaligned)
        && flash.erase(SECTOR_ADDR, SECTOR_ADDR + SECTOR_SIZE + 1) == Err(Error::Misaligned)
        && flash.erase(SECTOR_ADDR, flash.capacity() + SECTOR_SIZE)
            == Err(Error::AddressOutOfRange)
        && flash.erase(SECTOR_ADDR, SECTOR_ADDR + SECTOR_SIZE) == Ok(());
    if !ok10 {
        fail_step(&mut led, &mut delay, 10);
    }
    if flash.read(SECTOR_ADDR, &mut buf) != Ok(()) || buf != sector_expect(false) {
        fail_step(&mut led, &mut delay, 10);
    }

    // 全部通过：记录并熄灭停机。
    PASS.store(1, Ordering::Relaxed);
    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}
