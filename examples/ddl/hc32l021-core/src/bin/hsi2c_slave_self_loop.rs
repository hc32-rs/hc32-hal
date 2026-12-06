//! HSI2C 单实例自环：同一外设同时跑阻塞主机与中断从机。
//!
//! 本板只有一个 HSI2C 实例，主机与从机驱动各自要求独占该实例单例，
//! 因此这是该板上唯一能对从机驱动做完整收发验证的形态：
//!
//! - 主机（`main` 里阻塞轮询）与从机（`HSI2C` 中断里推进单步操作）
//!   的寄存器组相互独立（RM 17.3.4「I2C 从机逻辑独立于 I2C 主机逻辑
//!   运行」），共用同一对引脚 PA11（第 16 脚，SCL）/ PA10（第 15 脚，
//!   SDA，DS Rev1.20 表 3-2 的 AF6）——主机发出的波形直接被同实例的
//!   从机逻辑听到，**无需外部从机，无需回环线**；
//! - 接线：SDA 与 SCL 各经一只 **4.7 kΩ 上拉电阻接 VCC**（RM 17.3.2：
//!   I2C 是线与总线，驱动只把引脚配成开漏输出，上拉必须外接）；
//! - 构造顺序必须是**主机在前、从机在后**：两个构造函数都会关掉对方
//!   （`Hsi2c::new` 关从机、`Hsi2cSlave::new` 关主机），后构造的从机
//!   把 `SCR0.SEN` 重新置 1；此后从机一直保持监听，主机按 RM 17.3.3.1
//!   在每个事务开始置 `MCR.MEN`、结束清除，两者得以共存；
//! - 从机时钟延展三点全开（`ADRSTALL`/`RXSTALL`/`TXDSTALL`），每个
//!   事件之后总线都被本机拉低，中断里推进单步操作即可释放，因此
//!   100 kHz 下每个字节一次的中断往返完全跟得上。
//!
//! 共享方式：驱动方法都需要 `&mut self`，用
//! `cortex_m::interrupt::Mutex<RefCell<Option<Hsi2cSlave>>>` 把整个
//! 从机驱动连同传输状态包起来（主循环只在两轮事务之间借用，事务
//! 进行中让给中断；`free` 同时屏蔽中断，借用不会冲突）。
//!
//! 测试内容：
//!
//! 1. 主机 `write` 20 字节 → 从机在中断里收齐并比对；
//! 2. 主机 `read` 8 字节 → 从机在中断里从固定「寄存器表」发送并比对；
//! 3. 主机 `write_read`（写 4 字节 + 重复 START + 读 6 字节）→ 覆盖
//!    重复 START 的段边界（从机 `Finished(Restart)` 后在同一中断里
//!    接住新地址段）；
//! 4. 全程从机错误计数（BEF/FEF/ANV/超时）应为 0。
//!
//! 从机侧打开 `SIER` 的 AVIE/RDIE/TDIE/SDIE 四路（RM 17.5.16），每路
//! 中断都靠单步操作里的动作清标志（读 `SASR` / 读 `SRDR` / 写 `STDR`
//! / `SSCR` 清 RSF/SDF）；重复 START 不单开 RSIE——它之后紧跟新地址
//! 匹配，AVIE 中断经 `listen()` 顺手清掉遗留的 `RSF`。
//!
//! 预期现象：LED（PA12，第 20 脚，低电平点亮）常亮表示测试进行中，
//! 全部断言通过后熄灭；任一断言失败时程序停机（`panic-halt`），LED
//! 保持点亮。上拉电阻漏接时表现为主机超时/位错误，同样停在常亮。
//!
//! 板测状态：**未板测**（自环时序待上板确认；逻辑分析仪可直接在
//! PA10/PA11 上观察各段的 START/重复 START/STOP 波形）。

#![no_std]
#![no_main]

use core::cell::RefCell;

use cortex_m::delay::Delay;
use cortex_m::interrupt::Mutex;
use cortex_m::peripheral::NVIC;
use cortex_m_rt::entry;
use panic_halt as _;

use embedded_hal::i2c::I2c;

use hc32_ddl_hal::gpio::{Drive, Level, Output};
use hc32_ddl_hal::hsi2c::slave::{Config as SlaveConfig, Hsi2cSlave, Interrupt};
use hc32_ddl_hal::hsi2c::{Config as MasterConfig, Hsi2c, Hsi2cPeri};
use hc32_ddl_hal::peripherals::{PA10, PA11};
use hc32_ddl_hal::{Config as HalConfig, clock, pac};

/// 从机地址（自环两端一致，取 24C02 的常用地址）。
const SLAVE_ADDR: u8 = 0x50;

/// 主机速率（标准模式）。
const BAUDRATE: u32 = 100_000;

/// 主机写入、从机收下的报文。
const FRAME: &[u8] = b"HC32L021-HSI2C-SLAVE";
/// 从机接收缓冲容量（须不小于 `FRAME.len()`，超出部分会被应答后丢弃）。
const RX_CAP: usize = 32;
/// 从机「寄存器表」：主机读方向从中取数，取完按驱动约定补 0xFF。
const REGS: [u8; 8] = [0x10, 0x32, 0x54, 0x76, 0x98, 0xBA, 0xDC, 0xFE];

/// 主机读段长度（`write_read` 用，须不超过 `REGS.len()`）。
const WR_READ_LEN: usize = 6;
/// `write_read` 写段长度。
const WR_WRITE_LEN: usize = 4;

/// 从机与主循环共享的传输状态。
struct Shared {
    /// 从机驱动本体。`main` 构造后放入，之后只有中断借用。
    slave: Option<Hsi2cSlave<'static>>,
    /// 当前传输段方向。
    dir: Dir,
    /// 主机写段收到的字节。
    rx: [u8; RX_CAP],
    /// 主机写段已存入 `rx` 的字节数（`respond_to_write` 的游标，段开始
    /// 时由中断清零）。
    rx_len: usize,
    /// 主机读段已发送的字节数（`respond_to_read` 的游标，段开始时由
    /// 中断清零）。
    sent: usize,
    /// 从机错误计数（BEF/FEF/ANV/超时，驱动内部已复位从机恢复监听）。
    errors: u32,
}

/// 传输段方向。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Dir {
    /// 等待地址匹配。
    Idle,
    /// 主机写、从机接收。
    Write,
    /// 主机读、从机发送。
    Read,
}

static SHARED: Mutex<RefCell<Shared>> = Mutex::new(RefCell::new(Shared {
    slave: None,
    dir: Dir::Idle,
    rx: [0; RX_CAP],
    rx_len: 0,
    sent: 0,
    errors: 0,
}));

#[entry]
fn main() -> ! {
    let p = hc32_ddl_hal::init(HalConfig::default());
    debug_assert_eq!(clock::clocks().hclk.0, 4_000_000);
    // 只取 LED 与主机要用的单例，其余随 `..` 释放；从机一侧的实例与
    // 引脚已被主机占用，只能用 `steal()` 重新取得。
    let hc32_ddl_hal::peripherals::Peripherals {
        HSI2C,
        PA10,
        PA11,
        PA12,
        ..
    } = p;
    let mut led = Output::new(PA12, Level::High, Drive::High);
    let cp = unsafe { cortex_m::Peripherals::steal() };
    let mut delay = Delay::new(cp.SYST, clock::clocks().hclk.0);
    led.set_low();

    // 1) 主机在前：构造时会关掉从机模式（此时还没有从机在跑）。
    let mut master = Hsi2c::new(
        HSI2C,
        PA11,
        PA10,
        MasterConfig {
            baudrate: BAUDRATE,
            ..MasterConfig::default()
        },
    )
    .expect("HSI2C 主机应能配置该速率");

    // 2) 从机在后：构造时会关掉主机使能（MEN 本就是 0，主机在每个
    //    事务开始时重新置位），并把 SEN 重新置 1 开始监听。
    // safety: 单线程例程，实例与引脚单例刚被主机取得且只经 `master`
    // 使用，从机重新取得后同一时刻各只有一个持有者（RM 17.3.4：主机
    // 与从机寄存器组独立，同一实例上二者可并存）。
    let mut slave = Hsi2cSlave::new(
        unsafe { Hsi2cPeri::steal() },
        unsafe { PA11::steal() },
        unsafe { PA10::steal() },
        SlaveConfig::new(SLAVE_ADDR),
    )
    .expect("HSI2C 从机应能配置");

    // 打开从机侧四路中断，随后把驱动交给中断（经共享静态），最后才
    // 放开 NVIC 向量（中断号 18 HSI2C，RM 8.2.5 中断源表）。
    slave.enable_interrupt(Interrupt::AddressValid);
    slave.enable_interrupt(Interrupt::ReceiveData);
    slave.enable_interrupt(Interrupt::TransmitData);
    slave.enable_interrupt(Interrupt::Stop);
    cortex_m::interrupt::free(|cs| {
        SHARED.borrow(cs).borrow_mut().slave = Some(slave);
    });
    // safety: 向量已在 `hsi2c_irq` 模块里绑定好处理函数，驱动经
    // `Mutex<RefCell<_>>` 独占访问。
    unsafe { NVIC::unmask(pac::Interrupt::HSI2C) };

    // ---- 1) 主机写 20 字节，从机在中断里收齐 ----
    master
        .write(SLAVE_ADDR, FRAME)
        .expect("主机 write 应成功（检查 SCL/SDA 上拉电阻）");
    let (rx, rx_len) = wait_write_done(&mut delay, FRAME.len());
    assert_eq!(rx_len, FRAME.len(), "从机应收满整段报文");
    assert_eq!(&rx[..FRAME.len()], FRAME, "从机收到的内容应与发出一致");
    delay.delay_ms(10);

    // ---- 2) 主机读 8 字节，从机在中断里发送寄存器表 ----
    let mut plain = [0u8; REGS.len()];
    master
        .read(SLAVE_ADDR, &mut plain)
        .expect("主机 read 应成功");
    assert_eq!(plain, REGS, "从机发送的内容应与寄存器表一致");
    wait_idle(&mut delay);
    delay.delay_ms(10);

    // ---- 3) write_read：写段 + 重复 START + 读段 ----
    // 从机收到重复 START 时返回 Finished(Restart)，同一中断里经
    // listen() 接住新地址段转入发送（不依赖 RSIE 中断）。
    let mut wr = [0u8; WR_READ_LEN];
    master
        .write_read(SLAVE_ADDR, &FRAME[..WR_WRITE_LEN], &mut wr)
        .expect("主机 write_read 应成功");
    assert_eq!(wr, REGS[..WR_READ_LEN], "读段内容应与寄存器表前段一致");
    let (rx, rx_len) = wait_write_done(&mut delay, WR_WRITE_LEN);
    assert_eq!(rx_len, WR_WRITE_LEN, "写段应恰好收满");
    assert_eq!(&rx[..WR_WRITE_LEN], &FRAME[..WR_WRITE_LEN]);
    delay.delay_ms(10);

    // ---- 4) 全程无从机错误 ----
    let errors = cortex_m::interrupt::free(|cs| SHARED.borrow(cs).borrow().errors);
    assert_eq!(errors, 0, "从机不应出现 BEF/FEF/ANV/超时");

    // 通过：LED 熄灭，停机等复位。
    led.set_high();
    loop {
        delay.delay_ms(500);
    }
}

/// 等待从机回到监听（上一传输段已结束）。
///
/// 主机事务返回时 STOP 刚发出，从机的 SDF 中断可能落后一拍；下一段
/// 地址匹配到来前必须回到 `Idle`，否则中断会带着上一段的方向直接
/// `respond_*`，新地址没人读取，地址延展会挂死总线。
fn wait_idle(delay: &mut Delay) {
    let mut waited = 0u32;
    loop {
        let idle = cortex_m::interrupt::free(|cs| SHARED.borrow(cs).borrow().dir == Dir::Idle);
        if idle {
            return;
        }
        assert!(waited < 200, "从机未在 200 ms 内回到监听");
        delay.delay_ms(1);
        waited += 1;
    }
}

/// 等待主机写段收齐并拷出接收缓冲。
fn wait_write_done(delay: &mut Delay, expect: usize) -> ([u8; RX_CAP], usize) {
    let mut waited = 0u32;
    loop {
        let snapshot = cortex_m::interrupt::free(|cs| {
            let s = SHARED.borrow(cs).borrow();
            (s.dir, s.rx_len, s.rx)
        });
        if snapshot.0 == Dir::Idle && snapshot.1 >= expect {
            return (snapshot.2, snapshot.1);
        }
        assert!(waited < 200, "从机未在 200 ms 内收满 {expect} 字节");
        delay.delay_ms(1);
        waited += 1;
    }
}

/// HSI2C 中断向量与从机推进逻辑。
///
/// 每次中断最多做「接地址 + 推进一步」，靠单步操作里的动作清掉触发
/// 本次中断的标志（AVF→读 SASR、RDF→读 SRDR、TDF→写 STDR、
/// RSF/SDF→SSCR）；重复 START 结束上一段后在同一中断里经 `listen()`
/// 接住已匹配的新地址段。中断挂起期间总线被本机时钟延展拉住，处理
/// 应尽快返回。
mod hsi2c_irq {
    // 属性宏（宏命名空间）。
    use cortex_m_rt::interrupt;
    // PAC 导出的中断枚举别名（类型命名空间，PAC 里
    // `pub use Interrupt as interrupt`）：`#[interrupt]` 展开后用它
    // 核对向量确实存在。
    use hc32_ddl_hal::hsi2c::slave::{CommandKind, ReceiveStep, TransferEnd, TransmitStep};
    use hc32_ddl_hal::pac::interrupt;

    use super::{Dir, SHARED, Shared};

    #[interrupt]
    fn HSI2C() {
        cortex_m::interrupt::free(|cs| {
            let shared = &mut *SHARED.borrow(cs).borrow_mut();
            // 按字段拆借用：驱动、缓冲、游标互不相交。
            let Shared {
                slave,
                dir,
                rx,
                rx_len,
                sent,
                errors,
            } = shared;
            // 驱动尚未放入时（NVIC 先于构造放开才会发生）直接返回。
            let Some(slave) = slave.as_mut() else {
                return;
            };

            loop {
                // 尚未在本段中：先看地址是否匹配。
                if *dir == Dir::Idle {
                    match slave.listen() {
                        // 无事可做：不是寻址本机的中断（遗留 RSF/SDF 已
                        // 在 listen 里清掉）。
                        Ok(None) => break,
                        Ok(Some(command)) => match command.kind {
                            CommandKind::Write => {
                                *dir = Dir::Write;
                                *rx_len = 0;
                            }
                            CommandKind::Read => {
                                *dir = Dir::Read;
                                *sent = 0;
                            }
                        },
                        Err(_) => {
                            // 驱动内部已复位从机回监听，计数供主循环断言。
                            *errors += 1;
                            break;
                        }
                    }
                }

                // 推进当前段一步。
                let finished = match *dir {
                    Dir::Write => match slave.respond_to_write(rx, rx_len) {
                        Ok(ReceiveStep::Finished(end)) => Some(end),
                        Ok(_) => None,
                        Err(_) => {
                            *errors += 1;
                            break;
                        }
                    },
                    Dir::Read => {
                        // 发送源固定为寄存器表；主机读长不超过表长，超出
                        // 表长时驱动会补 0xFF（`Padded`），本例程不走。
                        match slave.respond_to_read(&super::REGS, sent) {
                            Ok(TransmitStep::Finished(end)) => Some(end),
                            Ok(_) => None,
                            Err(_) => {
                                *errors += 1;
                                break;
                            }
                        }
                    }
                    Dir::Idle => unreachable!("上面刚把 dir 从 Idle 推进走"),
                };

                match finished {
                    // 段正常结束。
                    Some(TransferEnd::Stop) => {
                        *dir = Dir::Idle;
                        break;
                    }
                    // 重复 START：新地址已匹配并延展着总线，接着 listen。
                    Some(TransferEnd::Restart) => *dir = Dir::Idle,
                    // 本步无事可做，等下一次中断。
                    None => break,
                }
            }
        });
    }
}
