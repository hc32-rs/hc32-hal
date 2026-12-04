# HC32L021 core 例程

本包是自制最小系统板，芯片为 **HC32L021C8PB**（Cortex-M0+，64 KiB Flash，TSSOP20，PA00~PA15 共 16 个 IO 全部引出）。在本目录运行 `cargo build --locked --release --bins`，将 `target/thumbv6m-none-eabi/release/` 下选定的同名 ELF 用支持该芯片的调试器烧录并复位。

| 程序 | 例程所需接线 | 预期现象 |
| --- | --- | --- |
| blinky | PA12（TSSOP20 第 20 脚）接低电平点亮的 LED：LED 阳极接 VCC，阴极经限流电阻接 PA12 | 每 500 ms 翻转一次（约 1 Hz）；上电初始为熄灭 |
| blinky_rc48m48 | 同上 | 同样约 1 Hz 闪烁；若时钟切换未生效（仍为 4 MHz）而延时按 48 MHz 计，每段会慢约 12 倍（约 6 s），一眼可辨 |

**LED 有效电平：PA12 输出 0 点亮、输出 1 熄灭**（低电平点亮）。例程构造引脚时初始输出高电平，避免上电瞬间误亮。

两个例程的差别只在时钟：

- `blinky` 走 `hc32_ddl_hal::init(Config::default())` 默认路径——装载 RC48M 4 MHz 出厂校准字（flash `0x0010_07BC`），系统时钟保持复位默认 RC48M 4 MHz、不分频（RM 6.6.2 `SYSCTRL0` 复位值 `0x0000_8001`），并用 `clock::clocks()` 断言 HCLK 为 4 MHz。
- `blinky_rc48m48` 传入 `clock::Config { rc48m: Rc48mFreq::Mhz48, .. }`，把 RC48M 从复位默认 4 MHz 切到 48 MHz 档（整字加载 `0x0010_07B0` 的出厂校准字，RM 6.2.2.2），并按 RM 4.2.2 把 `FLASH_CR.WAIT` 置 1（HCLK > 24 MHz），断言 HCLK 为 48 MHz。延时按切换后的 HCLK 计算，所以闪烁周期仍应约 1 Hz。

引脚注意事项：

- PA12 复位默认为**模拟端口**（`ADS` 复位值 `0x0000_93FF` 的位 12 为 1），驱动构造引脚时自动清对应位。
- PA13/SWDIO、PA14/SWCLK 复位默认为 SWD 调试端口；调试器连接期间不要把这两个脚当普通 GPIO 用（需先置 `SYSCTRL1.SWD_USE_IO`，见 `clock::set_swd_pin_gpio`）。
- 本系列只有 PA 端口可用：PB00 与 RESETB 复用，RM 7.3.1 说明其固定为数字输入上拉、7.5.2 寄存器表无 `PBDIR`/`PBOUT`，HAL 不发放 PB00。
- 本包不接外部晶振，例程也未覆盖 EXTH/RCL/XTL 时钟源路径；这三个源由 `hc32-ddl-hal` 的 `clock::Config` 支持，尚无板级例程。

`hc32-ddl-hal` 在 HC32L021 上已适配 SYSCTRL `ddl_v2_3` 时钟树与 GPIO `ddl_v3_2`（仅 PA 端口）；LPUART/SPI/ATIM3/CTIM/IWDT/ADC/VC/RTC/TRNG/HSI2C/CTRIM 等外设的驱动后端未适配。手册与 SDK 的差异见 [HC32L021 差异台账](../../../docs/sdk-doc-discrepancies/hc32l021.md)。

两个程序均已通过目标芯片的 debug 与 release 链接（`cargo build --bins`、`cargo build --locked --release --bins`）。板测状态：**未板测**；实测后按例程记录引脚、外设实例、IP 版本与观察到的行为（含 48 MHz 档下 `FLASH_CR.WAIT=1` 的取指稳定性）。
