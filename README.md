# hc32-hal

小华半导体 HC32 微控制器的 Rust HAL 工作区。两个 `no_std` crate 分别面向厂商 DDL 和 LL SDK 覆盖的芯片系列，各自维护版本和驱动。

| Crate | 数据来源 |
| --- | --- |
| [hc32-ddl-hal](hc32-ddl-hal/) | hc32-ddl-data |
| [hc32-ll-hal](hc32-ll-hal/) | hc32-ll-data |

已接入 hc32-metapac（path 依赖）。`hc32-ddl-hal` 已接入以下芯片系列，应用须一次恰好启用一个完整型号 feature：

- **HC32L110**（feature：`hc32l110b4pa`/`b6pa`/`b6ya`/`c4pa`/`c4ua`/`c6pa`/`c6ua`）：GPIO（`Flex`/`Input`/`Output`/`OutputOpenDrain`，embedded-hal 1.0）与时钟系统（`clock`：RCH/XTH/RCL/XTL 四源切换、HCLK/PCLK 分频、外设门控、频率快照；`clk_trim`：时钟校准与晶振失效监测；本系列无 PLL），不配置时钟树时运行于复位默认内部 RCH。板级例程包 [examples/ddl/hc32l110-stk/](examples/ddl/hc32l110-stk/)（HC32L110C6PA）已建立：`blinky`/`button_led`/`clock_div` 已通过目标链接，待板测。
- **HC32L13x**（feature：`hc32l130e8pa`/`f8ua`/`j8ta`/`j8ua`、`hc32l136j8ta`/`k8ta`）：数字 GPIO（`Flex`/`Input`/`Output`/`OutputOpenDrain`，embedded-hal 1.0；输出置位/清零走 PxBSET/PxBCLR 位操作寄存器）与时钟系统（RCH/XTH/RCL/XTL/PLL 五源切换、PLL 2~12 倍频、HCLK/PCLK 分频、外设门控、频率快照及 PA01/PA02 波形输出）；`Config::default()` 保持复位默认 RCH 4 MHz 并装载出厂 TRIM。L130 与 L136 共用同一寄存器布局（GPIO `ddl_v3_3` + SYSCTRL `ddl_v3_1`），引脚发放按封装分档（28/32/48/64 引脚），LQFP64（`hc32l136k8ta`）全部 56 个 IO 引出。六个料号均通过单料号 `cargo check`。板级例程包 [examples/ddl/hc32l136-stk/](examples/ddl/hc32l136-stk/)（HC32L136K8TA）已建立；板测状态见[系列与外设支持表](docs/peripheral-support.md)。
- **HC32F420**（feature：`hc32f420katb`）：已接入 GPIO 和时钟系统，具体能力与验证状态见[支持表](docs/peripheral-support.md#hc32f420-gpio)。
- **HC32L021**（feature：`hc32l021b8ub`、`hc32l021c8pb`、`hc32l021c8ub`）：已接入 GPIO、时钟、LPUART、HSI2C、ADC、VC、IWDT、FLASH 和 TRNG，以及 CTIM、CTRIM、ATIM3 的部分定时功能。CTIM 可选择六路 BTIM 基本定时或两路 GTIM 内部定时与比较配置；CTRIM 支持 PCLK/RCL 定时；ATIM3 支持模式 0 内部时钟重载计数。各模式的板测范围及尚未实现的功能见[支持表](docs/peripheral-support.md#hc32l021-atim)；HC32L021C8PB 的接线、运行方法和结果见[板级例程](examples/ddl/hc32l021-core/README.md)。

检查方式：`cargo check -p hc32-ddl-hal --target thumbv6m-none-eabi --features <芯片feature>`，无 feature 时会得到启用指引的编译错误。开发约定见 [AGENTS.md](AGENTS.md)。

例程按 `examples/<ddl 或 ll>/<开发板名>/src/bin/<例程名>.rs` 组织，每块开发板一个独立 Cargo 包（空 `[workspace]`，path 依赖 HAL 并固定板上芯片 feature）；例程日志输出推荐使用 SEGGER RTT。

各系列的驱动、例程和实测进度见[系列与外设支持表](docs/peripheral-support.md)。
