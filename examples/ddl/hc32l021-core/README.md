# HC32L021 core 例程

本包是自制最小系统板，芯片为 **HC32L021C8PB**（Cortex-M0+，64 KiB Flash，TSSOP20，PA00~PA15 共 16 个 IO 全部引出）。在本目录运行 `cargo build --locked --release --bins`，将 `target/thumbv6m-none-eabi/release/` 下选定的同名 ELF 烧录并复位。

## 烧录方式（probe-rs + 自定义目标定义）

调试器为 CherryUSB CMSIS-DAP（VID 0x0d28 / PID 0x0204）。上游 probe-rs 没有 HC32L021 目标，用 SDK 自带的官方 CMSIS-Pack 生成目标定义后加载：

```sh
target-gen pack ../../../../xh_ddl_sdk/HC32L021_DDL_Rev1.2.1/mcu/GCC/config/HDSC.HC32L02x.1.1.0.pack generated
mkdir -p ~/.probe-rs/targets
cp generated/HC32L02x-Series.yaml ~/.probe-rs/targets/
```

烧录/复位时传 `--chip HC32L021C8PB --chip-description-path ~/.probe-rs/targets/HC32L02x-Series.yaml`：

```sh
probe-rs download --chip HC32L021C8PB \
    --chip-description-path ~/.probe-rs/targets/HC32L02x-Series.yaml \
    target/thumbv6m-none-eabi/release/blinky
probe-rs reset --chip HC32L021C8PB \
    --chip-description-path ~/.probe-rs/targets/HC32L02x-Series.yaml
```

例程结果按「指示灯约定」由 LED 呈现，也可以在例程运行时用 SWD 读 GPIO 输出寄存器（PA_OUT = `0x4002_0D08`，bit12 为 1 表示 LED 熄灭）。持续闪烁例程以输出周期性变化为预期现象。

## 指示灯约定

LED 接在 PA12（TSSOP20 第 20 脚），**低电平点亮**（阳极接 VCC，阴极经限流电阻接 PA12）：

`blinky`、时钟和定时器闪烁例程持续运行，以各自说明的翻转频率为预期现象。下表适用于使用 LED 表示检查结果的例程。

| 现象 | 含义 |
| --- | --- |
| LED 常亮 | 测试进行中 |
| LED 熄灭 | 全部断言通过，程序停在此状态等待复位 |
| LED 常亮且程序停机 | 断言失败（`panic-halt` 停机，LED 停在点亮状态） |
| LED 连闪 N 次后常亮停机 | 例程分步检查失败，N 为失败步骤号（现用于 `flash_erase_write`，步骤号见例程文档与 `STEP` static） |
| LED 连闪 3 次后熄灭 | 未接从机，相关检查被跳过（见各例程说明） |
| LED 连闪 5 次后等待 5 秒 | 提示临时短接一根线（见 `hsi2c_master_errors`） |

包内不引入 SEGGER RTT 等日志依赖，结果通过 LED 呈现；需要看具体数值时用调试器读例程里的 `static` 变量（如 `lpuart1_frame_error` 的 `FRAME_BYTE`）。

## 例程一览

| 程序 | 例程所需接线 | 预期现象 |
| --- | --- | --- |
| blinky | PA12（TSSOP20 第 20 脚）接低电平点亮的 LED：LED 阳极接 VCC，阴极经限流电阻接 PA12 | 每 500 ms 翻转一次（约 1 Hz）；上电初始为熄灭 |
| blinky_rc48m48 | 同上 | 同样约 1 Hz 闪烁；若时钟切换未生效（仍为 4 MHz）而延时按 48 MHz 计，每段会慢约 12 倍（约 6 s），一眼可辨 |
| lpuart0_parity | PA11（第 16 脚，LPUART0_TXD）→ PA02（第 3 脚，LPUART1_RXD），PA01（第 2 脚，LPUART1_TXD）→ PA10（第 15 脚，LPUART0_RXD） | LED 常亮→熄灭；偶/奇校验一致时传输正常、不一致时接收端报 `Err(Parity)` |
| lpuart_dual | PA11（第 16 脚）→ PA10（第 15 脚），PA01（第 2 脚）→ PA02（第 3 脚） | LED 常亮→熄灭；LPUART0（115200）与 LPUART1（9600）同时工作、交替收发互不串扰 |
| lpuart1_echo | PA01（第 2 脚，LPUART1_TXD）→ 调试器串口 RX；调试器串口 TX → PA02（第 3 脚，LPUART1_RXD）；主机运行 `python3 uart_proxy.py echo` | LED 常亮→熄灭；经调试器 CDC 的 115200 与 9600 两档回环字节逐个比对通过，并核对 48 MHz 下的最低可用波特率边界 |
| lpuart1_stopbits | 同上；主机运行 `python3 uart_proxy.py stopbits` | LED 常亮→熄灭；1 位 / 1.5 位 / 2 位停止位各跑一遍经 CDC 的回环（代理丢弃 0x00），PA01 上连发 0x00 便于用示波器量停止位宽度 |
| lpuart1_interrupt | 同上；主机运行 `python3 uart_proxy.py interrupt` | LED 常亮→熄灭；接收中断收到的字节数与内容、发送完成中断次数均核对通过 |
| lpuart1_frame_error | 同上；主机运行 `python3 uart_proxy.py frameerr` | LED 常亮→熄灭，随后用「分隔闪 + 8 位二进制」显示帧错误后 `SBUF` 里的实际字节（低位在前）；主机检测到芯片 TX 拉低后回敬一次模拟 break |
| hsi2c_master_rw | PA10（第 15 脚，SDA）、PA11（第 16 脚，SCL），两者各经 4.7 kΩ 上拉接 VCC；接 7 位地址 0x50 的从机 | LED 常亮→熄灭；`write` / `read` / `write_read` / `transaction` 四类 API 与空读均通过；末尾单独一次事务后静默 3 s，供逻辑分析仪看 STOP 波形 |
| hsi2c_master_10bit | 同上；接 **10 位地址 0x2AA** 的从机 | LED 常亮→熄灭；10 位地址的写、读、`write_read`、`transaction` 均通过；线上两段序列（写向地址 + 重复 START + 读向头字节）待逻辑分析仪核对 |
| hsi2c_master_errors | 同上（不接从机）；按提示把 SDA（PA10，第 15 脚）短接到 GND | LED 常亮→熄灭；NACK、引脚低超时、软件超时三条错误路径与错误恢复均核对通过 |
| hsi2c_master_clock | **无需外部接线** | LED 常亮→熄灭；RC48M 4/6/32/48 MHz（含 32 MHz 二分得 16 MHz）各档下复查 I2C 速率与 UART 波特率 |
| hsi2c_lsel | PA02（第 3 脚，SDA）、PA11（第 16 脚，SCL），两者各经 4.7 kΩ 上拉接 VCC；接 7 位地址 0x50 的从机 | LED **亮 = `HSI2C_LSEL` = 0**、**灭 = `HSI2C_LSEL` = 1**，两种设置交替各做一次写事务，用示波器看电平识别窗口 |
| hsi2c_slave_self_loop | PA10（第 15 脚，SDA）、PA11（第 16 脚，SCL），两者各经 4.7 kΩ 上拉接 VCC；**无需外部从机、无需回环线**——单实例自环：`main` 里跑阻塞主机，`HSI2C` 中断里经 `Mutex<RefCell<Option<Hsi2cSlave>>>` 推进从机应答（同一实例主/从寄存器组独立，RM 17.3.4；构造顺序必须主机在前、从机在后，见例程文档注释） | LED 常亮→熄灭；主机 `write` 20 字节由中断收齐并比对、`read` 8 字节由中断从寄存器表发送并比对、`write_read` 覆盖重复 START 段边界（从机 `Finished(Restart)` 后同一中断接住新地址段），全程从机错误计数（BEF/FEF/ANV/超时）为 0 |
| adc_avcc | **无需外部接线**（VCAP 与 AVCC/3 都是内部通道） | LED 常亮→熄灭；VCAP + AVCC/3 两槽扫描（手工 `configure_sequence`→`start`→`wait_complete`→`read_results`），AVCC/3 码值 ≈1365（±150）、反推 AVCC 落在 1.8~5.5 V、VCAP 码值与理论值 4095×VCAP/AVCC 偏差 ≤10%，`clock()` = 4 MHz、`sample_rate()` = 250 ksps 断言；数值经 SWD 读 `VCAP_CODE`/`AVCC_DIV3_CODE`/`AVCC_MV` |
| adc_ain_pa03 | PA03（第 5 脚，AIN2）短接到 AVCC/DVCC（第 9 脚） | LED 常亮→熄灭；外部通道配模拟端口（`Flex::set_as_analog`，RM 18.4.1 步骤 1）后三槽 `blocking_read`，按 `码值 × AVCC ÷ 4095` 换算 PA03 电压与 AVCC 差 ≤100 mV、码值 ≥4000，`blocking_read_channel` 复测差 ≤40 码；数值经 SWD 读 `AIN2_CODE`/`AIN2_MV`/`AVCC_MV` |
| vc_compare | PA00（第 1 脚，VC0_INP0）接电位器滑动端（两端接 AVCC/GND），或接 0.2 V~AVCC−0.2 V 之间的电压（VC 共模范围，DS 表 5-27） | PA00 高于约 1/2 AVCC 时 LED 亮、低于时灭（轮询 50 ms，10 mV 迟滞 + 256 个 RC256K 周期数字滤波防抖）；VC0 分压 N 端 32/64 AVCC（RM 19.4.2）、中低偏置档、滤波后输出电平轮询（RM 19.4.5） |
| iwdt_reset | **无需外部接线**（PA12 LED 为板上固定接线） | 两轮循环：首轮 LED 常亮→喂狗 4 次（LED 慢闪 4 次，约 1 s 周期）→熄灭，约 3.2 s（RC10K ±50% 有偏差）后 IWDT 溢出复位芯片；次轮 LED 连闪 3 次（上次复位来自 IWDT，SDK `iwdt_reset` 例程同款指示）后熄灭停机；再次手动复位回到首轮 |
| flash_erase_write | **无需外部接线**（PA12 LED 为板上固定接线） | LED 常亮→熄灭；末扇区 0xFE00（扇区 127）擦除→u8/u16/u32 三种位宽写入→trait 读写与按扇区擦除→全扇区回读比对→收尾 SLOCK0 位图（恢复全片加锁 = 0）与两个报警标志零值检查；任一步骤失败 LED 短闪 N 次（N = 步骤号，对应 `STEP` static）后常亮停机；**不做全片擦除**（RM 4.3.2 从 Flash 内执行会被禁止，会擦掉运行中的程序） |
| atim_blinky | **无需额外接线**（PA12 板载 LED） | ATIM3 模式 0 重载定时，LED 约每 500 ms 翻转一次 |
| ctrim_timer | **无需额外接线**（PA12 板载 LED） | CTRIM 使用 PCLK 连续定时，LED 约每 500 ms 翻转一次 |
| gtim_basic | **无需额外接线**（PA12 板载 LED） | GTIM0 和 GTIM1 轮流单次定时，LED 约每 500 ms 翻转一次 |
| ctim_basic | **无需额外接线**（PA12 板载 LED） | BTIM0~5 轮流单次定时，LED 约每 500 ms 翻转一次 |
| spi_no_wire | 无需外部接线 | LED 常亮后熄灭表示两帧发送和等待完成；MISO 未接，不能证明数据正确 |
| spi_loopback | PA02（第 3 脚，MOSI）短接 PA01（第 2 脚，MISO）；PA03 为 SCK | LED 常亮后熄灭表示回环数据一致；需外部连线，待实测 |
| gpioaux_tclk | 示波器或频率计接 PA14（第 18 脚），共地 | HCLK/8 预期约 500 kHz；PA14 切换后 SWD 断开，需复位时接管；待实测 |
| rtc_calendar | **无需额外接线**（PA12 板载 LED） | LED 常亮约 6 秒后熄灭：RC48M 系统时钟与独立 RCL 下检查日历进位、运行时设时、同档重配及关闭 RCL 后报错；失败时常亮停机，SWD 读取 `RTC_STEP` 判断步骤 |
| trng_read | **无需外部接线**（PA12 LED 为板上固定接线） | LED 常亮→熄灭；上电首次生成后连续 8 组 64 位真随机数：每组非全 0/全 1、与上一组不同，8 组按位 OR 非 0、按位 AND 非全 1；`next_u64` 返回值与 `read_u64` 一致，`next_u32` 可用；样本与统计值经 SWD 读 `SAMPLES_LO`/`SAMPLES_HI`、`OR_BITS_*`、`AND_BITS_*`、`PASS` |

两个时钟例程的差别：

- `blinky` 走 `hc32_ddl_hal::init(Config::default())` 默认路径——装载 RC48M 4 MHz 出厂校准字（flash `0x0010_07BC`），系统时钟保持复位默认 RC48M 4 MHz、不分频（RM 6.6.2 `SYSCTRL0` 复位值 `0x0000_8001`），并用 `clock::clocks()` 断言 HCLK 为 4 MHz。
- `blinky_rc48m48` 传入 `clock::Config { rc48m: Rc48mFreq::Mhz48, .. }`，把 RC48M 从复位默认 4 MHz 切到 48 MHz 档（整字加载 `0x0010_07B0` 的出厂校准字，RM 6.2.2.2），并按 RM 4.2.2 把 `FLASH_CR.WAIT` 置 1（HCLK > 24 MHz）。延时按切换后的 HCLK 计算，所以闪烁周期仍应约 1 Hz。

## 调试器串口（CDC）与主机代理

`lpuart1_*` 系列例程把 LPUART1（PA01/PA02）接到调试器（CherryUSB CMSIS-DAP）的 CDC 串口，板上没有回环线——TX 和 RX 是到主机的两根独立导线。回环由主机代理完成：`uart_proxy.py`（需 pyserial）把收到的每个字节原样发回，各例程对应不同模式：

| 模式 | 例程 | 代理行为 |
| --- | --- | --- |
| `echo` | lpuart1_echo | 115200 档回环完一段报文后立即把串口切到 9600，再回环第二段 |
| `stopbits` | lpuart1_stopbits | 非 0x00 字节回环，0x00 一律丢弃（连发段不回环，避免污染下一段） |
| `interrupt` | lpuart1_interrupt | 全部字节回环 |
| `frameerr` | lpuart1_frame_error | 回环首个 0x3C 后立即降波特率连发两个 0x00 模拟 break，等芯片恢复后回环第二个 0x3C |

跨 CDC 的波特率要点：

- **主机必须按芯片的实际波特率采样**。复位默认 4 MHz 时 115200 的量化误差达 −3.55 %（实际 111111），主机按标称值采样会在帧尾采错；例程因此都配到 RC48M 48 MHz，115200 的实际值为 115384（+0.16 %），代理按 115384/9600 打开串口。
- 例程在换档前留了间隙（echo 500 ms；frameerr 重建前 50 ms），给主机留出切换/恢复 CDC 波特率的时间。
- **模拟 break**：本调试器的 CDC 不支持 `TIOCSBRK` ioctl（Errno 25），`tcsendbreak` 在 macOS 上有约 400 ms 固定延迟，都不可控。代理用「降到 9600 连发两个 0x00」模拟 break（每个约 0.94 ms 低电平，合计约 2 ms，对 115384 采样等于 20+ 帧的 break），芯片侧 `ISR.FE` 稳定置位。
- 需要看数值时用调试器读例程的 static 变量或寄存器：`FRAME_BYTE`（`lpuart1_frame_error`）、PA_OUT = `0x4002_0D08`、LPUART1 寄存器基址 `0x4000_8000`（SBUF/SCON/ISR/SCNT 偏移 0x00/0x04/0x10/0x18）。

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
2. 运行 `lpuart1_echo`（LPUART）或 `hsi2c_master_rw`（HSI2C）。
3. LPUART：测一个位周期的宽度 `T`，实际波特率 = `1 / T`；与例程报告的 `baudrate()` 比对（差值应在上面的量化误差范围内）。
4. HSI2C：测 SCL 的一个完整周期（上升沿到上升沿），实际 SCL 频率 = `1 / T`；与 `baudrate()` 比对。
5. 停止位宽度：运行 `lpuart1_stopbits`，测 PA01 上高电平脉冲的宽度（数据位全 0 时高电平只出现在停止位），115200 baud 下 1 位 / 1.5 位 / 2 位分别是 8.68 µs / 13.02 µs / 17.36 µs。

## 引脚注意事项

- PA12 复位默认为**模拟端口**（`ADS` 复位值 `0x0000_93FF` 的位 12 为 1），驱动构造引脚时自动清对应位。
- PA13/SWDIO、PA14/SWCLK 复位默认为 SWD 调试端口；调试器连接期间不要把这两个脚当普通 GPIO 用（需先置 `SYSCTRL1.SWD_USE_IO`，见 `clock::set_swd_pin_gpio`）。
- 本系列只有 PA 端口可用：PB00 与 RESETB 复用，RM 7.3.1 说明其固定为数字输入上拉、7.5.2 寄存器表无 `PBDIR`/`PBOUT`，HAL 不发放 PB00。
- 本包不接外部晶振；`rtc_calendar` 使用内部 RCL。EXTH/XTL 时钟源路径尚无板级例程。

## 驱动适配状态

`hc32-ddl-hal` 在 HC32L021 上已适配：

- SYSCTRL `ddl_v2_3` 时钟树（`clock/`）；
- GPIO `ddl_v3_2`（仅 PA 端口）；
- LPUART `ddl_v4`（LPUART0/LPUART1，波特率发生器在 LPUART 内部，不占定时器）；
- HSI2C `ddl_v1`（主机与从机；从机例程 `hsi2c_slave_self_loop`）；
- ADC `ddl_v2`（SQR 扫描转换，最多 4 个转换槽；例程 `adc_avcc`、`adc_ain_pa03`）；
- VC `ddl_v2_3`（VC0/VC1 模拟电压比较器：P/N 输入、64 阶分压、迟滞/偏置、数字滤波、极性/窗口/空白窗口、ATIM3 联动、引脚输出；例程 `vc_compare`）；
- IWDT `ddl_v1_2`（独立/窗口看门狗，KR 键值序列操作，溢出复位或中断，复位源查询；例程 `iwdt_reset`）；
- FLASH `ddl_v1`（紧凑型布局，无擦写时序寄存器：字节/半字/字编程、Sector 擦除、SLOCK0 保护位图、全片只读与读保护等级、报警标志/中断，每操作自动全片解锁/加锁并把 `CR.OP` 恢复读模式；例程 `flash_erase_write`）；
- TRNG `ddl_v1`（64 位真随机数；例程 `trng_read`）；
- RTC `ddl_v2_1`（RCL 32.768 kHz、24 小时制日历；例程 `rtc_calendar`）；
- BTIM `ddl_v1`（CTIM0/1 六路基本定时；例程 `ctim_basic`）；
- GTIM `ddl_v1_1`（CTIM0/1 内部定时与比较配置；例程 `gtim_basic`）；
- CTRIM 定时模式（PCLK/RCL 时钟；例程 `ctrim_timer`）；
- ATIM3 模式 0（内部时钟重载计数；例程 `atim_blinky`）。

SPI 主机与 GPIOAUX 已适配，例程见上表。手册与 SDK 的差异见 [HC32L021 差异台账](../../../docs/sdk-doc-discrepancies/hc32l021.md)。

## 构建与板测状态

### RTC 日历板测

运行 `cargo build --locked --release --bin rtc_calendar`，烧录 `target/thumbv6m-none-eabi/release/rtc_calendar` 并复位。使用板上 PA12 低电平点亮 LED，无需其他接线。程序每次启动都会覆盖 RTC 已保留的日期。系统时钟为 RC48M 4 MHz，独立启用 RCL 32.768 kHz 供 RTC 计时。LED 亮表示进行中，约 6 秒后熄灭表示全部通过；若持续亮并停机，用 SWD 读取 ELF 符号 `RTC_STEP`：0 为初始化与频率断言，1 为 2024-02-28 到 02-29，2 为 2023-02-28 到 03-01，3 为无效日期拒绝及 2024-12-31 到 2025-01-01，4 为 RCL 同档重配后读日期，5 为不提供 RCL 后读写返回时钟错误，6 为通过。新版例程不测 RTC 频率精度、复位保持或中断。

2026-12-19 新版例程板测：HC32L021C8PB 使用 RC48M 4 MHz 作系统时钟、RCL 32.768 kHz 作 RTC 时钟，CMSIS-DAP + probe-rs 烧录复位约 12 秒后 SWD 读得 PA_OUT=0x000052db（PA12=1，LED 熄灭），`RTC_STEP`=6；日历进位、同档重配和关闭 RCL 后错误返回均通过。

2026-12-19 旧版例程板测：HC32L021C8PB 使用 RCL 同时作为系统时钟和 RTC 时钟，CMSIS-DAP + probe-rs 烧录复位约 12 秒后 SWD 读得 PA_OUT=0x000052db（PA12=1，LED 熄灭），旧版 `RTC_STEP`=4；三组进位、星期和运行中设时断言通过。此结果不覆盖新版 RC48M 系统时钟与独立 RCL 的配置。

全部例程通过 `cargo build --locked --release --bins` 目标链接。

板测状态（2026-12-05，CherryUSB CMSIS-DAP + probe-rs 自定义目标定义，判定方式见「指示灯约定」与烧录小节）：

| 例程 | 结果 | 实测记录 |
| --- | --- | --- |
| spi_no_wire | ✅ | 2026-12-19，HC32L021C8PB，CMSIS-DAP + probe-rs：复位后 SWD 读 PA_OUT=0x000052db，PA12=1；两帧传输与 flush 返回成功。不验证 MISO 数据及线路波形。 |
| spi_loopback / gpioaux_tclk | 未测 | 前者需 PA02 与 PA01 短接；后者需测量 PA14 且会断开 SWD。 |
| blinky | ✅ | 用户目视约 1 Hz 闪烁；SWD 读 PA_OUT（0x4002_0D08）bit12 每 500 ms 翻转，复位默认 4 MHz 路径 + HCLK 断言通过 |
| blinky_rc48m48 | ✅ | 用户目视闪烁周期仍约 1 Hz（若未真正切到 48 MHz 会慢约 12 倍），时钟切换 + `FLASH_CR.WAIT` 生效 |
| hsi2c_master_clock | ✅ | 上电约 3 s 后 LED 熄灭（SWD 读 bit12=1）；RC48M 4/6/32/48 MHz（含 32 MHz 二分 16 MHz）各档下 I2C 速率与 UART 波特率复查全部通过 |
| lpuart1_echo | ✅ | 48 MHz 下 115384/9600 两档经 CDC 回环各 27 字节逐字节比对通过（代理日志）；含 48 MHz 最低波特率边界检查（183 baud 溢出、184 baud 可配，`baudrate()`=184） |
| lpuart1_stopbits | ✅ | 1/1.5/2 位停止位三档回环各 16 字节全对（回环 48 字节、丢弃连发 0x00 共 12288 字节）；停止位线波形待示波器 |
| lpuart1_interrupt | ✅ | 0x5A/0xA5 标志独立性 + 22 字节 `PATTERN` 中断收发（计数/异或）+ `TC` 发送完成中断全对；`wait_frame` 与 RX 等待上限已按 CDC 延迟放宽 |
| lpuart1_frame_error | ✅（连续 3 次） | FE 置位 → `Err(Frame)` → ICR 清除 → `SBUF` 两次读取一致 → 恢复后链路可用全链通过；`FRAME_BYTE` = 0x00（break 帧数据位全 0，SWD 实测）；host 用「9600 baud 两个 0x00」模拟 break |
| lpuart0_parity / lpuart_dual | 未测 | 需 PA10↔PA11 回环线或双 UART 交叉线，本次接线只有调试器串口（PA01/PA02） |
| hsi2c_master_rw / _10bit / _errors / hsi2c_lsel | 未测 | 需 I2C 上拉 + 0x50/0x2AA 从机或临时短接 SDA-GND，本次未接 |
| hsi2c_slave_self_loop | 未测 | 只需 I2C 上拉（无需从机），烧录即可观察（LED 熄灭 = 通过）；自环时序与从机中断往返待上板确认 |
| adc_avcc | 未测 | 无需外部接线，烧录即可观察（LED 熄灭 = 通过）；反推的 AVCC 与两路码值经 SWD 读 static 记录 |
| adc_ain_pa03 | 未测 | 需 PA03（第 5 脚）↔ AVCC/DVCC（第 9 脚）短接线，本次未接 |
| vc_compare | 未测 | 需 PA00（第 1 脚）接电位器滑动端或 0.2 V~AVCC−0.2 V 之间的电压；LED 随输入相对 1/2 AVCC 翻转，阈值与抖动待上板记录 |
| iwdt_reset | 未测 | 无需外部接线，烧录即可观察（两轮循环：慢闪 4 次→熄灭→约 3.2 s 自动复位→连闪 3 次后熄灭停机）；溢出时长实测与 RC10K 实际偏差待上板记录 |
| flash_erase_write | 未测 | 无需外部接线，烧录即可观察（LED 熄灭 = 通过；失败时短闪 N 次后常亮停机，N = `STEP` 步骤号）；擦写往返、`SLOCK_AFTER` = 0（收尾恢复全片加锁）与 `FLAGS` = 0（无报警）、`CAPACITY` = 0x0001_0000 经 SWD 读 static 记录 |
| atim_blinky | ✅ | 2026-12-19，CMSIS-DAP + probe-rs：PA_OUT 的 PA12 位采样到 0 和 1，模式 0 重载定时驱动 LED 翻转；精确周期和中断未验证 |
| ctrim_timer | ✅ | 改写后 LED 闪烁例程采样到 PA12 的 0/1 翻转。旧版断言例程：2026-12-19，HC32L021C8PB，CMSIS-DAP + probe-rs：复位后 SWD 读 PA_OUT=0x000052db，PA12=1；PCLK 下两次下溢、停止与清标志断言通过；RCL、DeepSleep、精确周期及首次装载未测 |
| gtim_basic | ✅ | 改写后 LED 闪烁例程采样到 PA12 的 0/1 翻转。旧版断言例程：2026-12-19，HC32L021C8PB，CMSIS-DAP + probe-rs：复位后 SWD 读 PA_OUT=0x000052db，PA12=1；GTIM0/1 定时断言及四通道比较寄存器回读通过，比较输出波形、精确周期和重启相位未测 |
| ctim_basic | ✅ | 改写后 LED 闪烁例程采样到 PA12 的 0/1 翻转。旧版断言例程：2026-12-19，HC32L021C8PB，CMSIS-DAP + probe-rs：复位后 SWD 读 PA_OUT=0x000052db，PA12=1（LED 熄灭），六路单次和连续模式的溢出、自停、清标志与停止断言通过；精确周期和重启相位未测 |
| trng_read | 未测 | 无需外部接线，烧录即可观察（LED 熄灭 = 通过）；8 组样本、`OR_BITS_*`/`AND_BITS_*` 与 `PASS` 经 SWD 读 static 记录，实际生成耗时待上板测量 |

经板测佐证的关键结论：

- **时钟树**：复位默认 4 MHz 与 48 MHz 切换（含 `FLASH_CR.WAIT=1`）在板上稳定运行；所有 `lpuart1_*` 例程均以 48 MHz 全速跑通，取指稳定。剩余待实测：写 `RC48M_CR` 后 STABLE 位行为、XTL/EXTH/RCL 路径（板无晶振）。
- **GPIO**：PA12 推挽输出、翻转、低电平点亮全部符合预期（blinky 系列佐证）。剩余待实测：复位后模拟端口写 `OUT` 锁存行为、复位后端口态（模拟 vs 高阻）。
- **LPUART（LPUART1 实例，IP `ddl_v4`）**：轮询回环、两档波特率量化、停止位三档、中断收发与标志清除独立、帧错误全链路与 `FRAME_BYTE` 均实测通过。剩余待实测：线波形（示波器）、`lpuart0_parity`/`lpuart_dual` 对应的校验模式与双实例并行（需补线）。
