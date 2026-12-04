# HC32L021 core 例程

本包是自制最小系统板，芯片为 **HC32L021C8PB**（Cortex-M0+，64 KiB Flash，TSSOP20，PA00~PA15 共 16 个 IO 全部引出）。在本目录运行 `cargo build --locked --release --bins`，将 `target/thumbv6m-none-eabi/release/` 下选定的同名 ELF 用支持该芯片的调试器烧录并复位。

## 指示灯约定

LED 接在 PA12（TSSOP20 第 20 脚），**低电平点亮**（阳极接 VCC，阴极经限流电阻接 PA12）：

| 现象 | 含义 |
| --- | --- |
| LED 常亮 | 测试进行中 |
| LED 熄灭 | 全部断言通过，程序停在此状态等待复位 |
| LED 常亮且程序停机 | 断言失败（`panic-halt` 停机，LED 停在点亮状态） |
| LED 连闪 3 次后熄灭 | 未接从机，相关检查被跳过（见各例程说明） |
| LED 连闪 5 次后等待 5 秒 | 提示临时短接一根线（见 `hsi2c_master_errors`） |

包内不引入 SEGGER RTT 等日志依赖，结果通过 LED 呈现；需要看具体数值时用调试器读例程里的 `static` 变量（如 `lpuart0_frame_error` 的 `FRAME_BYTE`）。

## 例程一览

| 程序 | 例程所需接线 | 预期现象 |
| --- | --- | --- |
| blinky | PA12（TSSOP20 第 20 脚）接低电平点亮的 LED：LED 阳极接 VCC，阴极经限流电阻接 PA12 | 每 500 ms 翻转一次（约 1 Hz）；上电初始为熄灭 |
| blinky_rc48m48 | 同上 | 同样约 1 Hz 闪烁；若时钟切换未生效（仍为 4 MHz）而延时按 48 MHz 计，每段会慢约 12 倍（约 6 s），一眼可辨 |
| lpuart0_echo | PA11（第 16 脚，LPUART0_TXD）短接 PA10（第 15 脚，LPUART0_RXD） | LED 常亮→熄灭；115200 与 9600 两档回环字节逐个比对通过，并核对复位默认 4 MHz 下的最低可用波特率边界 |
| lpuart0_stopbits | 同上 | LED 常亮→熄灭；1 位 / 1.5 位 / 2 位停止位各跑一遍回环，PA11 上连发 0x00 便于用示波器量停止位宽度 |
| lpuart0_interrupt | 同上 | LED 常亮→熄灭；接收中断收到的字节数与内容、发送完成中断次数均核对通过 |
| lpuart0_frame_error | 同上 | LED 常亮→熄灭，随后用「分隔闪 + 8 位二进制」显示帧错误后 `SBUF` 里的实际字节（低位在前） |
| lpuart0_parity | PA11（第 16 脚，LPUART0_TXD）→ PA02（第 3 脚，LPUART1_RXD），PA01（第 2 脚，LPUART1_TXD）→ PA10（第 15 脚，LPUART0_RXD） | LED 常亮→熄灭；偶/奇校验一致时传输正常、不一致时接收端报 `Err(Parity)` |
| lpuart_dual | PA11（第 16 脚）→ PA10（第 15 脚），PA01（第 2 脚）→ PA02（第 3 脚） | LED 常亮→熄灭；LPUART0（115200）与 LPUART1（9600）同时工作、交替收发互不串扰 |
| hsi2c_master_rw | PA10（第 15 脚，SDA）、PA11（第 16 脚，SCL），两者各经 4.7 kΩ 上拉接 VCC；接 7 位地址 0x50 的从机 | LED 常亮→熄灭；`write` / `read` / `write_read` / `transaction` 四类 API 与空读均通过；末尾单独一次事务后静默 3 s，供逻辑分析仪看 STOP 波形 |
| hsi2c_master_10bit | 同上；接 **10 位地址 0x2AA** 的从机 | LED 常亮→熄灭；10 位地址的写、读、`write_read`、`transaction` 均通过；线上两段序列（写向地址 + 重复 START + 读向头字节）待逻辑分析仪核对 |
| hsi2c_master_errors | 同上（不接从机）；按提示把 SDA（PA10，第 15 脚）短接到 GND | LED 常亮→熄灭；NACK、引脚低超时、软件超时三条错误路径与错误恢复均核对通过 |
| hsi2c_master_clock | **无需外部接线** | LED 常亮→熄灭；RC48M 4/6/32/48 MHz（含 32 MHz 二分得 16 MHz）各档下复查 I2C 速率与 UART 波特率 |
| hsi2c_lsel | PA02（第 3 脚，SDA）、PA11（第 16 脚，SCL），两者各经 4.7 kΩ 上拉接 VCC；接 7 位地址 0x50 的从机 | LED **亮 = `HSI2C_LSEL` = 0**、**灭 = `HSI2C_LSEL` = 1**，两种设置交替各做一次写事务，用示波器看电平识别窗口 |

两个时钟例程的差别：

- `blinky` 走 `hc32_ddl_hal::init(Config::default())` 默认路径——装载 RC48M 4 MHz 出厂校准字（flash `0x0010_07BC`），系统时钟保持复位默认 RC48M 4 MHz、不分频（RM 6.6.2 `SYSCTRL0` 复位值 `0x0000_8001`），并用 `clock::clocks()` 断言 HCLK 为 4 MHz。
- `blinky_rc48m48` 传入 `clock::Config { rc48m: Rc48mFreq::Mhz48, .. }`，把 RC48M 从复位默认 4 MHz 切到 48 MHz 档（整字加载 `0x0010_07B0` 的出厂校准字，RM 6.2.2.2），并按 RM 4.2.2 把 `FLASH_CR.WAIT` 置 1（HCLK > 24 MHz）。延时按切换后的 HCLK 计算，所以闪烁周期仍应约 1 Hz。

## LPUART 引脚选择依据

DS Rev1.20 第 3 章引脚表给出 TSSOP20 的脚号，第 3.2 节表 3-2「端口复用表」给出每个引脚可选的复用功能；RM 7.5.4.1 的 `PINxx_SEL` 编码是 `0b001 = AF1`、`0b010 = AF2`……（该表第一列表头写作 `AF0`，实际对应引脚名，功能列自 `AF1` 起，见差异台账）。本包例程按下面几组选取：

| 用途 | 引脚（TSSOP20 脚号） | 复用功能 | 复用编号 |
| --- | --- | --- | --- |
| LPUART0_TXD | PA11（16） | LPUART0_TXD（表 3-2 的 AF5 列） | AF5 |
| LPUART0_RXD | PA10（15） | LPUART0_RXD（AF5 列） | AF5 |
| LPUART1_TXD | PA01（2） | LPUART1_TXD（AF1 列） | AF1 |
| LPUART1_RXD | PA02（3） | LPUART1_RXD（AF1 列） | AF1 |

同表里 LPUART0 还有 PA04(AF1)/PA07(AF6)/PA14(AF5) 可作 TXD、PA03(AF1)/PA06(AF6)/PA13(AF5) 可作 RXD；LPUART1 还有 PA00(AF2)/PA08(AF6)/PA15(AF5) 可作 TXD、PA09(AF6)/PA12(AF5) 可作 RXD。本包选 PA10/PA11 与 PA01/PA02，是为了把 PA12 留给指示灯、避开 PA13/PA14 的 SWD 调试脚。

RXD 必须接上拉：RM 15.4.2 步骤 1 要求「配置 RXD 为输入并使能上拉电阻」，驱动默认打开内部上拉（`Config::rx_pull = Pull::Up`），所以回环线只需把 TXD 短接到 RXD，不需要外部电阻。

## HSI2C 引脚选择依据与电气要求

| 用途 | 引脚（TSSOP20 脚号） | 复用功能 | 复用编号 |
| --- | --- | --- | --- |
| HSI2C_SDA | PA10（15） | HSI2C_SDA（表 3-2 的 AF6 列） | AF6 |
| HSI2C_SCL | PA11（16） | HSI2C_SCL（AF6 列） | AF6 |
| HSI2C_SDA（仅 `hsi2c_lsel`） | PA02（3） | HSI2C_SDA（AF7 列） | AF7 |

PA10 + PA11 这组与厂商 SDK 例程 `hsi2c_mcu_master_poll` 一致。`hsi2c_lsel` 必须换成 PA02 + PA11：RM 7.3.8 写明通信电平选择功能「仅当 PA02 和 PA11 选择 HSI2C 功能时」才支持。

**电气要求（RM 17.3.2）**：I2C 是线与总线，驱动把 SCL/SDA 配成**开漏输出**（`OD = 1`，`DIR = 0`），**上拉电阻必须外接**（4.7 kΩ 典型，上拉到 VCC）。推挽输出会破坏线与语义。测 VOL/VOH 时用万用表或示波器在总线上量：主机拉低时 VOL 应满足 DS 的输出低电平指标，释放时 VOH 由外部上拉决定。

## 波特率与速率档位

| 外设 | 目标值 | 实际值来源 | 备注 |
| --- | --- | --- | --- |
| LPUART0/1 | 115200 / 9600 | `Lpuart::baudrate()` | 波特率 = `f_SCLK / (4 × SCNT)`（RM 15.3.4），`SCNT` 只能取整数，`OVER` 固定 4（RM 15.5.3 编码 0b10），因此实际值与目标值有量化误差 |
| HSI2C | 100 kHz（标准）/ 400 kHz（快速） | `Hsi2c::baudrate()` | SCL 周期只能取 `CLKHI + CLKLO + 2 + SCL_LATENCY` 的整数倍（RM 表 17-1） |

各档的实际量化误差（PCLK = 复位默认 4 MHz 时）：

| 目标 | 实际 | 相对误差 |
| --- | --- | --- |
| LPUART 115200 | 111111 | −3.55 %（`SCNT` = 9，只能取整） |
| LPUART 9600 | 9615 | +0.16 %（`SCNT` = 104） |
| HSI2C 100 kHz | 100000 | 0 % |
| HSI2C 400 kHz | 400000 | 0 % |

PCLK 提高后 LPUART 的量化误差迅速变小（48 MHz 下 115200 的实际值为 115384，误差 +0.16 %），`hsi2c_master_clock` 例程逐档核对这一关系。

### 波特率实测方法

1. 用示波器或逻辑分析仪接 PA11（LPUART0_TXD）或 PA11（HSI2C_SCL），地线接 AVSS/DVSS（第 7 脚）。
2. 运行 `lpuart0_echo`（LPUART）或 `hsi2c_master_rw`（HSI2C）。
3. LPUART：测一个位周期的宽度 `T`，实际波特率 = `1 / T`；与例程报告的 `baudrate()` 比对（差值应在上面的量化误差范围内）。
4. HSI2C：测 SCL 的一个完整周期（上升沿到上升沿），实际 SCL 频率 = `1 / T`；与 `baudrate()` 比对。
5. 停止位宽度：运行 `lpuart0_stopbits`，测 PA11 上高电平脉冲的宽度（数据位全 0 时高电平只出现在停止位），115200 baud 下 1 位 / 1.5 位 / 2 位分别是 8.68 µs / 13.02 µs / 17.36 µs。

## 引脚注意事项

- PA12 复位默认为**模拟端口**（`ADS` 复位值 `0x0000_93FF` 的位 12 为 1），驱动构造引脚时自动清对应位。
- PA13/SWDIO、PA14/SWCLK 复位默认为 SWD 调试端口；调试器连接期间不要把这两个脚当普通 GPIO 用（需先置 `SYSCTRL1.SWD_USE_IO`，见 `clock::set_swd_pin_gpio`）。
- 本系列只有 PA 端口可用：PB00 与 RESETB 复用，RM 7.3.1 说明其固定为数字输入上拉、7.5.2 寄存器表无 `PBDIR`/`PBOUT`，HAL 不发放 PB00。
- 本包不接外部晶振，例程也未覆盖 EXTH/RCL/XTL 时钟源路径；这三个源由 `hc32-ddl-hal` 的 `clock::Config` 支持，尚无板级例程。

## 驱动适配状态

`hc32-ddl-hal` 在 HC32L021 上已适配：

- SYSCTRL `ddl_v2_3` 时钟树（`clock/`）；
- GPIO `ddl_v3_2`（仅 PA 端口）；
- LPUART `ddl_v4`（LPUART0/LPUART1，波特率发生器在 LPUART 内部，不占定时器）；
- HSI2C `ddl_v1`（仅主机）。

SPI/ATIM3/CTIM/IWDT/ADC/VC/RTC/TRNG 等外设的驱动后端仍未适配。手册与 SDK 的差异见 [HC32L021 差异台账](../../../docs/sdk-doc-discrepancies/hc32l021.md)。

## 构建与板测状态

全部 13 个例程（既有 2 个 + 新增 11 个）均已通过目标芯片的 debug 与 release 链接（`cargo build --bins`、`cargo build --locked --release --bins`），无警告；仓库根与本包目录的 `cargo fmt --all -- --check` 均通过。

板测状态：**未板测**（本机无板）。各例程的断言都需要实物接线与仪器才能判定，上板后按例程记录实测结果、外设实例、IP 版本与观察到的行为，重点待实测项：

- LPUART 实际波特率与停止位波形（示波器/逻辑分析仪）；
- 帧错误后 `SBUF` 的实际字节与 `ISR.FE` 的置位时机（RM 15.3.5 未声明帧错误时接收的数据是否有效）；
- 中断收发的标志清除独立性（`RC`/`TC`/`FE`/`PE` 各自独立清除）；
- HSI2C 的重复 START 序列、10 位地址两段序列、以及**主机使能关闭（`MCR.MEN = 0`）后总线上是否多出一个 STOP**（RM 17.3.3.2：主机被禁用时发送缓冲区被持续清空，缓冲区空后 I2C 自动生成 STOP 条件）——这是优先级最高的待实测项；
- HSI2C 的 VOL/VOH 与 3.3 V / 1.8 V 下的电平识别窗口（`HSI2C_LSEL` 与 DS 表 5-22 注 2 的冲突项）。
