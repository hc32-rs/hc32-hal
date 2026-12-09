//! 独立看门狗（HC32L021，IWDT `ddl_v1_2`）。
//!
//! IWDT 由独立 RC10K 低精度 RC 振荡器（约 10 kHz，RM 14.1）驱动，主时钟
//! 故障时仍能工作，Active/Sleep/DeepSleep 模式下均继续计数（RM 表 2-2
//! 功能/模块运行状态）。12 位递减计数器，溢出时间 = (重载值 + 1) × 分频
//! ÷ 10 kHz，约 0.4 ms~209.7 s（RM 表 14-1）。
//!
//! 全部操作经键值寄存器 `KR` 的特定写入完成（RM 14.5.2）：0xCCCC 启动、
//! 0xAAAA 重载（喂狗）、依次 0x1234/0x5678 停止、0x5555 解除 `CR`/`ARR`/
//! `WINR` 写保护（其余键值重新上锁，RM 14.3.7）。与 HC32L110 的 WDT
//! 不同，本 IP 支持停止后再启动，配置保持不变（RM 14.3.6）。
//!
//! 工作模式由 `WINR` 与 `ARR` 的相对大小决定（RM 14.3.2/14.3.3）：
//! 独立看门狗模式（`WINR ≥ ARR`）只在计数到 0 时溢出；窗口看门狗模式
//! （`WINR < ARR`）在计数到 0 **或**计数器仍大于窗口值时喂狗都会溢出，
//! 即喂狗只能发生在计数值 ≤ 窗口值之后。[`Config::window`] 为 `None`
//! 时驱动显式写 `WINR = 0xFFF` 强制独立模式，避免沿用上一次运行遗留
//! 的窗口值。
//!
//! 溢出动作二选一：复位（[`Action::Reset`]，芯片复位、`RESET_FLAG.IWDT`
//! 置位，RM 6.6.8）或中断（[`Action::Interrupt`]，`ACTION=1` 且 `IE=1`，
//! NVIC #22（RM 8.2.5），溢出置 `SR.OV`，需在中断处理中写 `SR` 清零，
//! RM 14.3.4）。[`Config::pause_in_deepsleep`] 置位时计数器在 DeepSleep
//! 期间自动暂停，退出后继续（RM 14.3.5）。
//!
//! API 形态参照 Embassy STM32 的 `wdg::IndependentWatchdog`：[`Iwdt::new`]
//! 按厂商 `IWDT_Init` 的序列（SDK `driver/src/iwdt.c`，RM 14.4.1/14.4.2）
//! 完成启动与全部寄存器配置并开始计数，[`Iwdt::feed`] 喂狗，[`Iwdt::stop`]
//! 停止。中断模式的标志清除（[`Iwdt::clear_overflow_flag`]）与复位源查询
//! （[`Iwdt::reset_caused_by_iwdt`]）为关联函数，便于中断处理程序在无
//! `&mut` 句柄时调用。
//!
//! ```
//! # use hc32_ddl_hal::iwdt;
//! // RC10K 32 分频、重载值 999：约 3.2 s 溢出复位（RM 表 14-1）。
//! let mut wdt = iwdt::Iwdt::new(iwdt::Config::reset(iwdt::Prescaler::Div32, 999));
//! wdt.feed();
//! # wdt.stop();
//! ```
//!
//! # 溢出时间口径（RM 与 SDK 的差异）
//!
//! RM 表 14-1 的最短/最长时间按 **(ARR + 1) 拍**计（ARR = 0x000 仍为
//! 0.4 ms，ARR = 0xFFF 时 4096 拍），SDK `iwdt.c` 例程注释则按 ARR 拍
//! 计（溢出时间 = 计数值 ÷ 10000 × 分频）。本驱动以 RM 表 14-1 为准，
//! [`Config::timeout_millis`] 返回 (reload + 1) 拍的标称时长，两者相差
//! 一拍（0.1 ms × 分频），已登记差异台账。另注：RC10K 为低精度 RC
//! 振荡器，标称时长仅供估算，建议在半个溢出时间内喂狗。

use crate::pac;

/// `KR` 键值：启动 IWDT 计数器（RM 14.5.2）。
const KEY_START: u16 = 0xCCCC;
/// `KR` 键值：重载计数值（喂狗，RM 14.5.2）。
const KEY_RELOAD: u16 = 0xAAAA;
/// `KR` 键值：解除 `CR`/`ARR`/`WINR` 写保护（RM 14.3.7；须在启动后写入）。
const KEY_UNLOCK: u16 = 0x5555;
/// `KR` 键值：停止看门狗的第一步，与 [`KEY_STOP_2`] 依次写入（RM 14.3.6）。
const KEY_STOP_1: u16 = 0x1234;
/// `KR` 键值：停止看门狗的第二步（RM 14.3.6）。
const KEY_STOP_2: u16 = 0x5678;

/// `CR`/`ARR`/`WINR` 写入后等同步标志清零的超时上限（轮询次数）。
///
/// 同步标志（`SR.CRF/ARRF/WINRF`）由 RC10K 时钟域在数个周期（每拍约
/// 0.1 ms 级）内清零；按本系列最低的系统时钟 RCL 32.768 kHz、每轮询数
/// 个周期估算，该上限对应约 18 s，远大于所需，超时说明硬件异常。
const SYNC_TIMEOUT: u32 = 100_000;

/// IWDT 计数时钟对 RC10K（约 10 kHz 低精度 RC，RM 14.1/3.1）的分频
/// （`CR.PRS`，RM 14.5.3）。
///
/// 判别值即寄存器编码。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Prescaler {
    /// 4 分频（编码 0），计数一拍 0.4 ms。
    Div4,
    /// 8 分频（编码 1），计数一拍 0.8 ms。
    Div8,
    /// 16 分频（编码 2），计数一拍 1.6 ms。
    Div16,
    /// 32 分频（编码 3），计数一拍 3.2 ms。
    Div32,
    /// 64 分频（编码 4），计数一拍 6.4 ms。
    Div64,
    /// 128 分频（编码 5），计数一拍 12.8 ms。
    Div128,
    /// 256 分频（编码 6），计数一拍 25.6 ms。
    Div256,
    /// 512 分频（编码 7），计数一拍 51.2 ms。
    Div512,
}

impl Prescaler {
    /// 分频系数（RM 14.5.3 PRS 位表）。
    pub const fn divisor(self) -> u32 {
        match self {
            Prescaler::Div4 => 4,
            Prescaler::Div8 => 8,
            Prescaler::Div16 => 16,
            Prescaler::Div32 => 32,
            Prescaler::Div64 => 64,
            Prescaler::Div128 => 128,
            Prescaler::Div256 => 256,
            Prescaler::Div512 => 512,
        }
    }

    /// 计数一拍的标称时长，单位微秒（RC10K ÷ 分频，RM 表 14-1 的
    /// 0.1 ms × 分频口径）。
    pub const fn tick_micros(self) -> u32 {
        self.divisor() * 100
    }
}

/// IWDT 溢出后的动作（`CR.ACTION`/`CR.IE`，RM 14.3.4）。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Action {
    /// 产生芯片复位（`ACTION = 0`），`RESET_FLAG.IWDT` 置位（RM 6.6.8）。
    Reset,
    /// 产生中断（`ACTION = 1` 且 `IE = 1`，NVIC #22（RM 8.2.5），`rt`
    /// feature 下的 [`crate::pac::interrupt`]），溢出置 `SR.OV`，需在
    /// 中断处理中调用 [`Iwdt::clear_overflow_flag`] 清除（RM 14.3.4）。
    /// 「标志不清除则中断持续触发」为合理推断，RM 未逐字说明。
    Interrupt,
}

/// IWDT 配置。
///
/// `window` 与独立/窗口模式的对应关系见 [`Iwdt`] 模块文档。
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Config {
    /// 计数时钟分频。
    pub prescaler: Prescaler,
    /// 重载值（`ARR`，RM 14.5.4），12 位 `0x000~0xFFF`；计数器重载为该
    /// 值后递减，减到 0 溢出。
    pub reload: u16,
    /// 溢出后的动作。
    pub action: Action,
    /// DeepSleep 期间暂停计数（`CR.PAUSE`，RM 14.3.5）。
    pub pause_in_deepsleep: bool,
    /// 窗口值（`WINR`，RM 14.5.6）。`None` = 独立看门狗模式（驱动写
    /// `WINR = 0xFFF`）；`Some(w)` 且 `w < reload` = 窗口看门狗模式，
    /// 计数值大于 `w` 时喂狗会触发溢出（RM 14.3.2）。
    pub window: Option<u16>,
}

impl Config {
    /// 溢出产生芯片复位（独立看门狗模式，RM 14.4.2 配置流程）。
    pub const fn reset(prescaler: Prescaler, reload: u16) -> Self {
        Self {
            prescaler,
            reload,
            action: Action::Reset,
            pause_in_deepsleep: false,
            window: None,
        }
    }

    /// 溢出产生中断（独立看门狗模式，RM 14.3.4 配置）。
    ///
    /// 中断模式需在 NVIC 侧使能 IWDT 向量（#22，`rt` feature 下的
    /// [`crate::pac::interrupt`]），本驱动只负责模块级配置。
    pub const fn interrupt(prescaler: Prescaler, reload: u16) -> Self {
        Self {
            prescaler,
            reload,
            action: Action::Interrupt,
            pause_in_deepsleep: false,
            window: None,
        }
    }

    /// 标称溢出时间，单位毫秒（RM 表 14-1 的 (ARR + 1) 拍口径；RC10K
    /// 为低精度 RC，实际时长有偏差，仅供估算）。
    ///
    /// 结果为整数毫秒向下取整：Div4 档一拍 0.4 ms，`reload ≤ 1` 时
    /// 标称不足 1 ms 会返回 0；需要亚毫秒精度时改用
    /// [`Prescaler::tick_micros`] 自行折算。
    pub const fn timeout_millis(&self) -> u32 {
        (self.reload as u32 + 1) * self.prescaler.divisor() / 10
    }
}

/// 轮询等待直到 `f` 返回 true；超时 panic（见 [`SYNC_TIMEOUT`] 说明）。
fn wait_sync(f: impl Fn() -> bool) {
    let mut remaining = SYNC_TIMEOUT;
    while !f() {
        remaining -= 1;
        if remaining == 0 {
            panic!(
                "hc32-ddl-hal: IWDT 同步标志等待超时（SR.CRF/ARRF/WINRF 未按预期清零），请核对 IWDT 时钟与门控状态"
            );
        }
    }
}

/// IWDT 驱动。
///
/// 单例外设，无需持有引脚或 DMA 资源；[`Iwdt::new`] 打开
/// `PERI_CLKEN0.IWDT` 门控（RM 6.6.9 位 15；「门控关闭后配置寄存器
/// 不可写」为比照同寄存器 FLASH 位说明的推断，对 IWDT 手册未逐字
/// 说明）后按 SDK `IWDT_Init` 的序列完成启动与配置
/// （RM 14.4.1/14.4.2）：写
/// 0xCCCC 启动、0x5555 解锁（写保护须在启动后解除，RM 14.3.7）、等
/// `SR.CRF/ARRF/WINRF` 同步标志清零，再依次写 `CR`、`ARR`，最后按
/// 独立/窗口模式收尾（窗口模式写 `WINR` 由硬件自动重载计数器；独立
/// 模式显式喂狗一次使计数器从复位初值 0xFFF 切到新重载值）。
///
/// 溢出时间请按 [`Config::timeout_millis`] 与 RC10K 的精度余量规划
/// 喂狗周期，建议在半个溢出时间内喂狗。
pub struct Iwdt {
    _private: (),
}

impl Iwdt {
    /// 按 [`Config`] 配置并启动 IWDT。
    ///
    /// IWDT 可在运行中重新配置：解锁序列（RM 14.3.7）对启动前后均有效，
    /// 重写 `ARR` 后独立模式经收尾喂狗把计数器同步到新值，窗口模式经
    /// `WINR` 写入的自动重载同步（RM 14.3.2）。
    ///
    /// # Panics
    ///
    /// `reload` 或 `window` 超出 12 位范围（0x000~0xFFF）时 panic；同步
    /// 标志等待超时时 panic（[`SYNC_TIMEOUT`]）。
    pub fn new(config: Config) -> Self {
        crate::clock::enable_peripheral(crate::clock::PeripheralGate::Iwdt, true);

        let reload = config.reload;
        let window = config.window;
        assert!(
            reload <= 0xFFF,
            "hc32-ddl-hal: IWDT 重载值超出 12 位 ARR 范围 0x000~0xFFF"
        );
        if let Some(w) = window {
            assert!(
                w <= 0xFFF,
                "hc32-ddl-hal: IWDT 窗口值超出 12 位 WINR 范围 0x000~0xFFF"
            );
        }

        // 启动 → 解锁（RM 14.3.7：写保护在启动后经 0x5555 解除）。
        write_key(KEY_START);
        write_key(KEY_UNLOCK);
        // 三个寄存器的同步标志都清零后才可写入（SDK IWDT_Init 同序）。
        wait_sync(|| {
            let sr = pac::IWDT.sr().read();
            !sr.crf() && !sr.arrf() && !sr.winrf()
        });

        // CR：分频 + 溢出动作 + DeepSleep 暂停（RM 14.5.3）。
        pac::IWDT.cr().write(|w| {
            w.set_prs(config.prescaler as u8);
            w.set_ie(matches!(config.action, Action::Interrupt));
            w.set_action(matches!(config.action, Action::Interrupt));
            w.set_pause(config.pause_in_deepsleep);
        });
        wait_sync(|| !pac::IWDT.sr().read().crf());

        // ARR：重载值（RM 14.5.4）。
        pac::IWDT.arr().write(|w| w.set_arr(reload));
        wait_sync(|| !pac::IWDT.sr().read().arrf());

        match window {
            // 窗口看门狗模式：WINR 写入后硬件自动重载计数器为 ARR
            // （RM 14.3.2），无需再喂狗（RM 14.4.1 步骤 6~7）。
            Some(w) => {
                pac::IWDT.winr().write(|v| v.set_winr(w));
                wait_sync(|| !pac::IWDT.sr().read().winrf());
            }
            // 独立看门狗模式：强制 WINR 回到 ≥ 任何 ARR 的 0xFFF，避免
            // 沿用上次运行遗留的窗口值进入窗口模式（RM 14.3.3 的独立
            // 模式条件 WINR ≥ ARR）；再喂狗一次把计数器同步到新 ARR
            // （RM 14.4.2 步骤 6，SDK IWDT_Init 独立分支同序）。
            None => {
                pac::IWDT.winr().write(|w| w.set_winr(0xFFF));
                wait_sync(|| !pac::IWDT.sr().read().winrf());
                wait_sync(|| pac::IWDT.sr().read().run());
                write_key(KEY_RELOAD);
            }
        }

        Self { _private: () }
    }

    /// 喂狗：把计数器重载为 `ARR`（RM 14.5.2 键值 0xAAAA）。
    ///
    /// 窗口看门狗模式下计数值仍大于窗口值时喂狗会直接触发溢出
    /// （RM 14.3.2），只能在计数值 ≤ 窗口值后调用。
    pub fn feed(&mut self) {
        write_key(KEY_RELOAD);
    }

    /// 停止看门狗：向 `KR` 依次写入 0x1234、0x5678（RM 14.3.6）。
    ///
    /// 停止后配置保持，[`Iwdt::start`] 可按原配置重新运行。两步写入
    /// 之间不得插入其他 `KR` 写入（两步键值序列的常规要求）——手册未
    /// 逐字说明插入写入的后果，不作依赖。
    pub fn stop(&mut self) {
        write_key(KEY_STOP_1);
        write_key(KEY_STOP_2);
    }

    /// 启动（或停止后重新启动）看门狗：向 `KR` 写入 0xCCCC
    /// （RM 14.3.6/14.5.2），配置保持不变。
    pub fn start(&mut self) {
        write_key(KEY_START);
    }

    /// IWDT 是否正在运行（`SR.RUN`，RM 14.5.5 位 4）。
    pub fn is_running() -> bool {
        pac::IWDT.sr().read().run()
    }

    /// 溢出标志是否置位（`SR.OV`，RM 14.5.5 位 3）。
    ///
    /// 中断模式下该标志置位后需在处理中调用
    /// [`Iwdt::clear_overflow_flag`] 清除（RM 14.3.4）。
    pub fn overflow_pending() -> bool {
        pac::IWDT.sr().read().ov()
    }

    /// 清除溢出标志：向 `SR` 写 0（RM 14.5.5 说明，SDK
    /// `IWDT_OverFlagClear` 同）。
    ///
    /// 关联函数以便中断处理程序（NVIC #22，RM 8.2.5）在无 `&mut` 句柄
    /// 时调用；`SR` 其余位为只读，整字写 0 不影响它们。
    pub fn clear_overflow_flag() {
        pac::IWDT.sr().write(|w| w.set_ov(false));
    }

    /// 上次复位是否由 IWDT 溢出引起（`RESET_FLAG.IWDT`，RM 6.6.8 位 3）。
    ///
    /// 该标志需软件清除（RM 6.6.8 说明：程序判断本次复位源后应清除该
    /// 寄存器）；`clear = true` 时顺带写 0 清除本次标志。上电复位时
    /// `RESET_FLAG` 复位值为 0x03（RM 6.6.8，IWDT 位为 0）；其余复位
    /// 类型下各标志的状态手册未说明。复位标志寄存器在本系列位于
    /// SYSCTRL 偏移 0x1C（无独立 RESET 外设实例）。
    pub fn reset_caused_by_iwdt(clear: bool) -> bool {
        let caused = pac::SYSCTRL.reset_flag().read().iwdt_flag();
        if clear {
            pac::SYSCTRL.reset_flag().modify(|w| w.set_iwdt_flag(false));
        }
        caused
    }
}

/// 向 `KR` 写入键值（只写寄存器，RM 14.5.2）。
fn write_key(key: u16) {
    pac::IWDT.kr().write(|w| w.set_kr(key));
}
