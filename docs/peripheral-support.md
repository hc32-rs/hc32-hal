# 系列与外设支持情况

| 符号 | 状态 | 填写条件 |
| --- | --- | --- |
| ✅ | 已测试 | 对应系列的板上例程实测通过，链接到记录了芯片、板卡、实例、测试功能与结果的例程或测试记录。 |
| 🧪 | 已编写待测试 | 驱动和对应例程均已为目标芯片构建，待上板验证。 |
| 🧩 | 已编写缺例程 | 已为该系列实现驱动，缺少演示该功能的板级例程。 |
| ⬜ | 未编写 | 系列有此外设，HAL 驱动尚未实现。 |
| ➖ | 无此外设 | 按当前系列外设清单，该系列没有此行对应的外设类型。 |

行名沿用各数据仓库 `data/csv/register_versions.csv` 的 `kind`，列为系列。填写时同时核对同目录的 `peripherals.csv` 外设实例清单和寄存器版本映射。若芯片手册与清单有出入，以对应型号的手册为准。单元格描述已覆盖的功能；同系列存在多种实例、模式或封装时，请在链接记录中注明覆盖范围。其他系列即使复用同一驱动，也须分别记录板测状态。

HC32F175 已由数据工具暂停支持，未纳入 LL 表。

## DDL（20 个系列）

### HC32A052 至 HC32F052

| 外设 | HC32A052 | HC32A136 | HC32F002 | HC32F003 | HC32F005 | HC32F030 | HC32F052 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| adc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| adt | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| aes | ➖ | ⬜ | ➖ | ➖ | ➖ | ⬜ | ➖ |
| atim | ⬜ | ➖ | ⬜ | ➖ | ➖ | ➖ | ⬜ |
| bgr | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| btim | ⬜ | ➖ | ⬜ | ➖ | ➖ | ➖ | ⬜ |
| can | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ |
| clk_trim | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| crc | ⬜ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ⬜ |
| ctrim | ⬜ | ➖ | ⬜ | ➖ | ➖ | ➖ | ⬜ |
| debug_active | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| dmac | ⬜ | ⬜ | ➖ | ➖ | ➖ | ⬜ | ⬜ |
| eau | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ |
| flash | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| gpio | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| gpioaux | ⬜ | ➖ | ⬜ | ➖ | ➖ | ➖ | ⬜ |
| gtim | ⬜ | ➖ | ⬜ | ➖ | ➖ | ➖ | ⬜ |
| hdiv | ➖ | ⬜ | ➖ | ➖ | ➖ | ⬜ | ➖ |
| i2c | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| i2cslv | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ |
| iwdt | ⬜ | ➖ | ⬜ | ➖ | ➖ | ➖ | ⬜ |
| lcd | ➖ | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ |
| lptim | ⬜ | ⬜ | ➖ | ➖ | ➖ | ➖ | ⬜ |
| lpuart | ⬜ | ⬜ | ⬜ | ➖ | ➖ | ➖ | ⬜ |
| lvd | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| opa | ⬜ | ⬜ | ➖ | ➖ | ➖ | ⬜ | ⬜ |
| pca | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| pcnt | ➖ | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ |
| ram | ⬜ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ⬜ |
| reset | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| rtc | ⬜ | ⬜ | ➖ | ➖ | ➖ | ➖ | ⬜ |
| spi | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| sysctrl | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| tim | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| trng | ➖ | ⬜ | ➖ | ➖ | ➖ | ⬜ | ➖ |
| uart | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| usart | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ |
| vc | ⬜ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ⬜ |
| wdt | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| wwdt | ⬜ | ➖ | ⬜ | ➖ | ➖ | ➖ | ⬜ |

### HC32F072 至 HC32L110

| 外设 | HC32F072 | HC32F17x | HC32F19x | HC32F420 | HC32L021 | HC32L07x | HC32L110 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| adc | ⬜ | ⬜ | ⬜ | ⬜ | [🧪](#hc32l021-adc) | ⬜ | [🧪](#hc32l110-adc) |
| adt | ⬜ | ⬜ | ⬜ | ➖ | ➖ | ⬜ | [🧪](#hc32l110-adt) |
| aes | ⬜ | ⬜ | ⬜ | ➖ | ➖ | ⬜ | ➖ |
| atim | ➖ | ➖ | ➖ | ⬜ | [✅](../examples/ddl/hc32l021-core/README.md#构建与板测状态) | ➖ | ➖ |
| bgr | ⬜ | ⬜ | ⬜ | ➖ | ➖ | ⬜ | [🧪](#hc32l110-bgr) |
| bt | ➖ | ➖ | ➖ | ➖ | ➖ | ➖ | [🧪](#hc32l110-bt) |
| btim | ➖ | ➖ | ➖ | ⬜ | [✅](../examples/ddl/hc32l021-core/README.md#构建与板测状态) | ➖ | ➖ |
| can | ⬜ | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ |
| clk_trim | ⬜ | ⬜ | ⬜ | ➖ | ➖ | ⬜ | [🧩](#hc32l110-clk_trim) |
| crc | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ⬜ | [🧪](#hc32l110-crc) |
| ctrim | ➖ | ➖ | ➖ | ⬜ | [✅](../examples/ddl/hc32l021-core/README.md#构建与板测状态) | ➖ | ➖ |
| cts | ⬜ | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ |
| dac | ⬜ | ⬜ | ⬜ | ➖ | ➖ | ⬜ | ➖ |
| debug_active | ⬜ | ⬜ | ⬜ | ➖ | ➖ | ⬜ | ➖ |
| dmac | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ⬜ | ➖ |
| flash | ⬜ | ⬜ | ⬜ | ⬜ | [🧪](#hc32l021-flash) | ⬜ | [🧩](#hc32l110-flash) |
| gpio | ⬜ | ⬜ | ⬜ | [🧩](#hc32f420-gpio) | [✅](../examples/ddl/hc32l021-core/README.md#构建与板测状态) | ⬜ | [🧪](#hc32l110-gpio) |
| gpioaux | ➖ | ➖ | ➖ | ⬜ | [🧪](#hc32l021-gpioaux) | ➖ | ➖ |
| gtim | ➖ | ➖ | ➖ | ⬜ | [✅](../examples/ddl/hc32l021-core/README.md#构建与板测状态) | ➖ | ➖ |
| hdiv | ⬜ | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ |
| hsi2c | ➖ | ➖ | ➖ | ➖ | [🧪](#hc32l021-hsi2c)（时钟档位已板测，见下） | ➖ | ➖ |
| i2c | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ⬜ | ⬜ |
| i2s | ⬜ | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ |
| iwdt | ➖ | ➖ | ➖ | ⬜ | [🧪](#hc32l021-iwdt) | ➖ | ➖ |
| lcd | ➖ | ⬜ | ⬜ | ➖ | ➖ | ⬜ | ➖ |
| lptim | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ | [🧪](#hc32l110-lptim) |
| lpuart | ⬜ | ➖ | ➖ | ➖ | [✅](../examples/ddl/hc32l021-core/README.md#构建与板测状态)（覆盖 LPUART1 实例） | ⬜ | [🧪](#hc32l110-lpuart) |
| lvd | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| opa | ⬜ | ⬜ | ⬜ | ➖ | ➖ | ⬜ | ➖ |
| pca | ⬜ | ⬜ | ⬜ | ➖ | ➖ | ⬜ | [🧪](#hc32l110-pca) |
| pcnt | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ |
| ram | ⬜ | ⬜ | ⬜ | ➖ | ➖ | ⬜ | ⬜ |
| reset | ⬜ | ⬜ | ⬜ | ➖ | ➖ | ⬜ | ⬜ |
| rtc | ➖ | ➖ | ➖ | ➖ | [✅](../examples/ddl/hc32l021-core/README.md#rtc-日历板测)（日历） | ⬜ | ⬜ |
| spi | ⬜ | ⬜ | ⬜ | ⬜ | [✅](../examples/ddl/hc32l021-core/README.md#构建与板测状态)（仅传输完成状态） | ⬜ | ⬜ |
| sysctrl | ⬜ | ⬜ | ⬜ | [🧩](#hc32f420-sysctrl) | [✅](../examples/ddl/hc32l021-core/README.md#构建与板测状态)（覆盖 RC48M 4/48 MHz 与各档速率复查） | ⬜ | [🧪](#hc32l110-sysctrl) |
| tim | ⬜ | ⬜ | ⬜ | ➖ | ➖ | ⬜ | ➖ |
| trng | ⬜ | ⬜ | ⬜ | ➖ | [🧪](#hc32l021-trng) | ⬜ | ➖ |
| uart | ⬜ | ⬜ | ⬜ | ➖ | ➖ | ⬜ | [🧪](#hc32l110-uart) |
| usart | ➖ | ➖ | ➖ | ⬜ | ➖ | ➖ | ➖ |
| usbfs | ⬜ | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ |
| vc | ⬜ | ⬜ | ⬜ | ⬜ | [🧪](#hc32l021-vc) | ⬜ | [🧪](#hc32l110-vc) |
| wdt | ⬜ | ⬜ | ⬜ | ➖ | ➖ | ⬜ | [🧪](#hc32l110-wdt) |
| wwdt | ➖ | ➖ | ➖ | ⬜ | ➖ | ➖ | ➖ |

### HC32L12x 至 HC32L19x

| 外设 | HC32L12x | HC32L13x | HC32L16x | HC32L17x | HC32L18x | HC32L19x |
| --- | --- | --- | --- | --- | --- | --- |
| adc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| adt | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| aes | ⬜ | [🧪](#hc32l13x-aes) | ⬜ | ⬜ | ⬜ | ⬜ |
| bgr | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| clk_trim | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| crc | ⬜ | [🧪](#hc32l13x-crc) | ⬜ | ⬜ | ⬜ | ⬜ |
| ctrim | ⬜ | ➖ | ⬜ | ➖ | ⬜ | ➖ |
| dac | ➖ | ➖ | ⬜ | ⬜ | ⬜ | ⬜ |
| debug_active | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| dmac | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| flash | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| gpio | ⬜ | [🧪](#hc32l13x-gpio) | ⬜ | ⬜ | ⬜ | ⬜ |
| hdiv | ➖ | ⬜ | ➖ | ➖ | ➖ | ➖ |
| hsi2c | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ |
| i2c | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| iwdt | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ |
| lcd | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| lptim | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| lpuart | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| lvd | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| opa | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| pca | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| pcnt | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| ram | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| reset | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| rtc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| spi | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| sysctrl | ⬜ | [🧪](#hc32l13x-sysctrl) | ⬜ | ⬜ | ⬜ | ⬜ |
| tim | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| trng | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| uart | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| usart | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ |
| vc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| vctrim | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ |
| wdt | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| wwdt | ⬜ | ➖ | ⬜ | ➖ | ⬜ | ➖ |

## LL（26 个系列）

### HC32A448 至 HC32F120

| 外设 | HC32A448 | HC32A460 | HC32A472 | HC32A4A0 | HC32A4A8 | HC32F115 | HC32F120 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| adc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| aes | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ | ➖ |
| aos | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| can | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| cmp | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| cmp_common | ➖ | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ |
| cmu | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| crc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| ctc | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| dac | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| dbgc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| dcu | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| dma | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| dmc | ➖ | ➖ | ➖ | ⬜ | ⬜ | ➖ | ➖ |
| dvp | ➖ | ➖ | ➖ | ⬜ | ⬜ | ➖ | ➖ |
| efm | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| emb | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| emb_ctl1 | ➖ | ➖ | ⬜ | ➖ | ➖ | ➖ | ➖ |
| ermu | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ | ➖ |
| eth | ➖ | ➖ | ➖ | ⬜ | ⬜ | ➖ | ➖ |
| fcm | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| fcm_common | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ | ➖ |
| fmac | ➖ | ➖ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| gpio | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| hash | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| hrpwm | ➖ | ➖ | ➖ | ⬜ | ➖ | ➖ | ➖ |
| i2c | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| i2s | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ➖ | ➖ |
| icg | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| intc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| keyscan | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| mau | ➖ | ➖ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| mcan | ⬜ | ➖ | ➖ | ➖ | ⬜ | ➖ | ➖ |
| mcanram | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ | ➖ |
| mdio | ➖ | ➖ | ⬜ | ➖ | ➖ | ➖ | ➖ |
| mpu | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| nfc | ➖ | ➖ | ➖ | ⬜ | ⬜ | ➖ | ➖ |
| ots | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| peric | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| pke | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ | ➖ |
| pla | ➖ | ➖ | ⬜ | ➖ | ➖ | ➖ | ➖ |
| pwc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| qspi | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| rmu | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| rtc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| sdioc | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ➖ | ➖ |
| ske | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ | ➖ |
| smc | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| spi | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| sramc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| swdt | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| tmr | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| tmr0 | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| tmr2 | ➖ | ➖ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| tmr4 | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| tmr4_ecer | ➖ | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ |
| tmra | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| tmrb | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ | ⬜ |
| trng | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| usart | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| usbfs | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| usbhs | ➖ | ➖ | ➖ | ⬜ | ⬜ | ➖ | ➖ |
| vref | ➖ | ➖ | ⬜ | ➖ | ➖ | ➖ | ➖ |
| wdt | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |

### HC32F155 至 HC32F452

| 外设 | HC32F155 | HC32F334 | HC32F336 | HC32F431 | HC32F448 | HC32F451 | HC32F452 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| adc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| aes | ➖ | ➖ | ➖ | ➖ | ⬜ | ⬜ | ⬜ |
| aos | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| can | ➖ | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ |
| cmp | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| cmp_common | ➖ | ➖ | ➖ | ⬜ | ➖ | ⬜ | ⬜ |
| cmu | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| crc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| ctc | ⬜ | ⬜ | ⬜ | ➖ | ⬜ | ➖ | ➖ |
| dac | ➖ | ⬜ | ⬜ | ➖ | ⬜ | ➖ | ➖ |
| dbgc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| dbgc_t | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ | ➖ |
| dcu | ➖ | ➖ | ➖ | ⬜ | ⬜ | ⬜ | ⬜ |
| dma | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| efm | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| emb | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| fcm | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| gpio | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| hall | ➖ | ➖ | ➖ | ⬜ | ➖ | ➖ | ➖ |
| hash | ➖ | ➖ | ➖ | ➖ | ⬜ | ⬜ | ⬜ |
| hrpwm | ➖ | ⬜ | ⬜ | ➖ | ➖ | ➖ | ➖ |
| i2c | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| i2s | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ | ⬜ |
| icg | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| intc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| keyscan | ➖ | ➖ | ➖ | ➖ | ⬜ | ⬜ | ⬜ |
| mau | ➖ | ➖ | ➖ | ⬜ | ➖ | ➖ | ➖ |
| mcan | ➖ | ⬜ | ⬜ | ➖ | ⬜ | ➖ | ➖ |
| mcanram | ➖ | ⬜ | ⬜ | ➖ | ➖ | ➖ | ➖ |
| mpu | ➖ | ⬜ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ |
| ots | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ | ⬜ |
| peric | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| pla | ➖ | ⬜ | ⬜ | ➖ | ➖ | ➖ | ➖ |
| pwc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| qspi | ➖ | ➖ | ➖ | ➖ | ⬜ | ⬜ | ⬜ |
| rmu | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| rtc | ⬜ | ⬜ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ |
| sdioc | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ | ⬜ |
| smc | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ | ➖ |
| spi | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| sramc | ➖ | ⬜ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ |
| swdt | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| tmr | ➖ | ⬜ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ |
| tmr0 | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| tmr4 | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| tmr4_ecer | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ | ⬜ |
| tmra | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| tmrb | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ | ➖ |
| trng | ➖ | ➖ | ➖ | ➖ | ⬜ | ⬜ | ⬜ |
| usart | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| usbfs | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ | ⬜ |
| wdt | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |

### HC32F460 至 HC32K116

| 外设 | HC32F460 | HC32F467 | HC32F472 | HC32F4A0 | HC32F4A2 | HC32F4A8 | HC32K116 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| adc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| aes | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ | ➖ |
| aos | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| can | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| cmp | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| cmp_common | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ | ➖ |
| cmu | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| crc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| ctc | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| dac | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| dbgc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| dbgc_t | ➖ | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ |
| dcu | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| dma | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| dmc | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| dvp | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| efm | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| emb | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| emb_ctl1 | ➖ | ➖ | ⬜ | ➖ | ➖ | ➖ | ➖ |
| ermu | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ |
| eth | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| fcm | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| fcm_common | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ |
| fmac | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| gpio | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| hash | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| hrpwm | ➖ | ➖ | ➖ | ⬜ | ⬜ | ➖ | ➖ |
| i2c | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| i2s | ⬜ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| icg | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| icga | ➖ | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ |
| icgb | ➖ | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ |
| intc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| keyscan | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| mau | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| mcan | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ | ⬜ |
| mcanram | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ | ⬜ |
| mdio | ➖ | ➖ | ⬜ | ➖ | ➖ | ➖ | ➖ |
| mpu | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| nfc | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| ots | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| peric | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| pke | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ |
| pla | ➖ | ➖ | ⬜ | ➖ | ➖ | ➖ | ➖ |
| pwc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| qspi | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| rmu | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| rtc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| sdioc | ⬜ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| ske | ➖ | ➖ | ➖ | ➖ | ➖ | ⬜ | ➖ |
| smc | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| spi | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| sramc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| swdt | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| tmr | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| tmr0 | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| tmr2 | ➖ | ➖ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| tmr4 | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| tmr4_ecer | ⬜ | ➖ | ➖ | ➖ | ➖ | ➖ | ➖ |
| tmra | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| trng | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| usart | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| usbfs | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |
| usbhs | ➖ | ⬜ | ➖ | ⬜ | ⬜ | ⬜ | ➖ |
| vref | ➖ | ➖ | ⬜ | ➖ | ➖ | ➖ | ➖ |
| wdt | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ➖ |

### HC32K118 至 HC32M458

| 外设 | HC32K118 | HC32M120 | HC32M413 | HC32M441 | HC32M458 |
| --- | --- | --- | --- | --- | --- |
| adc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| aos | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| cmp | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| cmp_common | ➖ | ➖ | ⬜ | ➖ | ➖ |
| cmu | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| crc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| ctc | ⬜ | ⬜ | ➖ | ⬜ | ➖ |
| dac | ➖ | ➖ | ➖ | ⬜ | ➖ |
| dbgc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| dbgc_t | ⬜ | ⬜ | ➖ | ➖ | ➖ |
| dcu | ➖ | ➖ | ⬜ | ⬜ | ➖ |
| dfm | ➖ | ➖ | ➖ | ➖ | ⬜ |
| dma | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| efm | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| efm2 | ➖ | ➖ | ➖ | ➖ | ⬜ |
| emb | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| fcm | ⬜ | ➖ | ⬜ | ⬜ | ⬜ |
| gpio | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| hall | ➖ | ➖ | ⬜ | ➖ | ➖ |
| i2c | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| icg | ➖ | ⬜ | ⬜ | ⬜ | ⬜ |
| icga | ⬜ | ➖ | ➖ | ➖ | ➖ |
| icgb | ⬜ | ➖ | ➖ | ➖ | ➖ |
| intc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| keyscan | ➖ | ➖ | ➖ | ⬜ | ➖ |
| mau | ➖ | ➖ | ⬜ | ➖ | ⬜ |
| mcan | ⬜ | ➖ | ➖ | ➖ | ➖ |
| mcanram | ⬜ | ➖ | ➖ | ➖ | ➖ |
| mpu | ➖ | ➖ | ➖ | ⬜ | ➖ |
| peric | ⬜ | ➖ | ⬜ | ⬜ | ⬜ |
| pwc | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| rmu | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| rtc | ⬜ | ➖ | ➖ | ⬜ | ➖ |
| spi | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| sramc | ⬜ | ➖ | ➖ | ⬜ | ⬜ |
| swdt | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| tmr | ➖ | ➖ | ➖ | ⬜ | ➖ |
| tmr0 | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| tmr2 | ⬜ | ⬜ | ➖ | ➖ | ➖ |
| tmr4 | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| tmra | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| tmrb | ➖ | ⬜ | ➖ | ➖ | ➖ |
| trng | ➖ | ➖ | ➖ | ➖ | ⬜ |
| usart | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ |
| wdt | ➖ | ➖ | ⬜ | ⬜ | ⬜ |

## 状态说明条目

### HC32L110 gpio

🧪 已编写待测试。`hc32-ddl-hal`（feature `hc32l110b4pa`/`b6pa`/`b6ya`/`c4pa`/`c4ua`/`c6pa`/`c6ua`）实现了 DDL v2 精简端口布局的 GPIO：`Flex`/`Input`/`Output`/`OutputOpenDrain`，寄存器经 hc32-metapac typed 访问器操作（P0–P3 的 DIR/IN/OUT/ADS/DR/PU/PD/OD 与逐引脚 `Pxy_SEL`，入口 `gpio/mod.rs` + 寄存器后端 `gpio/gpio_v2.rs`）。覆盖范围：

- 数字输入/推挽输出/开漏输出，上下拉与驱动能力（PxDR 高/低档）配置；
- embedded-hal 1.0 数字 trait；
- 16 引脚封装（B 系列）不暴露未引出的 P03/P32/P33/P34，`init()` 按数据手册第 4 章表下注为其使能上拉。

未覆盖：端口中断（HIE/LIE/RIE/FIE/STAT/ICLR，向量 PORT0–3）、复用功能编号 API、P00/RESETB 输入。HC32L110C6PA 的 `blinky` 和 `button_led` 已链接（覆盖 GPIO 输出翻转、输入上拉与有效电平），待板测；分频波形的输出侧由 `clock_div` 例程佐证（见 sysctrl 条目）。

### HC32L110 sysctrl

🧪 已编写待测试。`hc32-ddl-hal`（feature 同上）实现了 SYSCTRL `ddl_v2_2` 时钟驱动 `clock/`（入口 `clock/mod.rs` + 寄存器后端 `clock/sysctrl_v2_2.rs`）：RCH/XTH/RCL/XTL 四源配置与切换（RM 3.2.1 标准流程，含 SYSCTRL2 解锁、XTH 稳定后 10ms 软件延时、FLASH_CR.WAIT >24MHz 处理、RCH 换频逐级步进）、HCLK（1~128）/PCLK（1~8）分频、`clocks()` 频率快照、18 项外设门控、SysTick 参考时钟选择、HCLK/PCLK 波形输出（P24/P31，供 `clock_div` 例程观测）。本芯片无 PLL（DS/RM/SDK 三方一致）。覆盖范围：

- `Config` 默认 = 复位态（RCH 4 MHz、不分频）；XTH 晶振按 DS 7.3.7 推荐驱动档、支持 P01 外部输入；XTL 32.768k 晶振/P14 外部输入；
- RCH 4/8/16/22.12/24 MHz 出厂校准档位（flash 0x00100C00 区），运行中换频走 RM 3.2.7 方案 1 逐级步进；
- 运行期单项开关：深度休眠唤醒用 RCH、XTL 常开、RTC 低功耗、RESET/SWD 引脚改 GPIO、时钟故障检测（SDK 定义，RM 位表缺失已登记差异台账）；
- SYSTICK_CR 的 XTL/RCL/SystemClk/8/XTH 参考时钟与 STCALIB 读取。

未覆盖：低功耗模式切换本身（WFI/DeepSleep 管理归后续 power 模块）、CLK_TRIM 中断绑定（IRQ31 归中断框架）。待 `clock_div.rs` 板测后升级 ✅。

### HC32L110 clk_trim

🧩 已编写缺例程。`hc32-ddl-hal` 的 `clk_trim.rs` 实现 CLKTRIM `ddl_v1`（RM 19 章）：校准模式阻塞测量（`calibrate_blocking` 返回 REFCNT/CALCNT 频率比，溢出返回 `None` 提示缩短校准时间）、监测模式（仅 XTH/XTL 被监测，`start_monitor` + `events()` 轮询 + `clear_faults`）。模块级 `CR.IE` 开关已提供，NVIC IRQ31 绑定留待中断框架。待例程与板测后升级 ✅。

### HC32L110 wdt

🧪 已编写待测试。`hc32-ddl-hal` 的 `wdt.rs` 实现 WDT `ddl_v1`（RM 14 章）：16 档溢出时间（1.6 ms~52.4 s，`Period`）、溢出后复位或中断两种动作（`Config::reset`/`Config::interrupt`）、启动/喂狗序列（WDT_RST 依次写 0x1E、0xE1）、运行/中断/计数器状态查询、`RESET_FLAG.WDT` 复位原因查询与清除。构造时开启 PERI_CLKEN.WDT 门控。HC32L110C6PA 的 `wdt_reset_loop` 已链接（覆盖复位模式：溢出档 1.64 s、每 500 ms 喂狗不溢出、停止喂狗约 1.64 s 后溢出复位、复位后 `RESET_FLAG.WDT` 读出与清除；溢出档实际时长由停喂段计时核对）。NVIC #22 中断模式与 WOV=8 档 500 ms 标称值存疑（见差异台账）留待后续验证。待板测后升级 ✅。

### HC32L110 crc

🧪 已编写待测试。`hc32-ddl-hal` 的 `crc.rs` 实现 CRC `ddl_v1`（RM 20 章，仅 CRC_RESULT @0x04 与 CRC_DATA @0x80 两个寄存器，RM 20.5.1）：CRC-16（多项式 x¹⁶+x¹²+x⁵+1 = 0x1021，RM 20.2/20.3.2）、初值 0xFFFF（RM 20.4.1 第一步），构造时开启 PERI_CLKEN.CRC 门控（RM 3.5.8 位 26）。覆盖范围：

- 编码模式（RM 20.4.1）：`init`（写 0xFFFF）→ `feed_bytes`/`feed_u16`/`feed_u32` 三种位宽写入（RM 20.3.3"位宽一致、先低后高"，值数组按小端序列化）→ `result`；`compute_*` 一步封装；
- 校验模式（RM 20.3.1/20.4.2）：`check_bytes`/`check_u16`/`check_u32`，数据后以一次 16 位写追加校验值再读 FLAG；
- 无中断（RM 第 20 章无中断资源，NVIC 未分配 CRC IRQ）。

未覆盖/待板测：FLAG 判定机制、校验值追加位序、输入/输出是否反转及有无异或输出均 RM 未说明（见差异台账 HC32L110 CRC 条目，含 T1~T4 板测矩阵）；算法等价性 CRC-16/CCITT-FALSE（`"123456789"` → 0x29B1）属手册外推断。HC32L110C6PA 的 `crc` 例程已链接（覆盖 T1 位序、T2 FLAG 机制与篡改判定、T3 混宽一致性、T4 空序列初值，LED 指示结果），板测后升级 ✅。

### HC32L110 flash

🧩 已编写缺例程。`hc32-ddl-hal` 的 `flash/` 实现 FLASH `ddl_v3`（入口 `flash/mod.rs` + 寄存器后端 `flash/flash_v3.rs`；L021 的 ddl_v1 布局接入时从原单文件 `flash.rs` 拆分，L110 代码原样迁入 flash_v3.rs、公开 API 与行为不变（独立审阅确认）；RM 7 章，基址 0x4002_0000）：擦写时序参数装载（`configure_timing(hclk)` 按 RM 7.4 表 7-1 公式缩放八个 FLASH_Tx 寄存器，校验 1~32 MHz，非 4 MHz 时钟经 `clock::init` 切换后须重新装载）、字节/半字/字编程与 Sector（512 B）/全片擦除（RM 7.3，操作前后自动全片解锁/加锁，与 SDK 同做法）、SLOCK 保护位图读写（RM 7.6，每 2 KB 一位）、报警标志与中断使能（IF0/IF1、IE 位 0/1，NVIC #30 `FLASH_RAM`）、embedded-storage 0.3 `ReadNorFlash`/`NorFlash`（READ_SIZE 1、WRITE_SIZE 1、ERASE_SIZE 512）。受保护寄存器（FLASH_Tx/CR/SLOCK）经 BYPASS 0x5A5A/0xA5A5 序列在 PRIMASK 临界区改写并回读校验（RM 7.7）；容量取自 RM 26.3 容量寄存器（16 KB 的 B4/C4 与 32 KB 的 B6/C6 通用），读等待周期 FLASH_CR.WAIT 由 clock 模块管理（RM 7.5）。SDK `flash.c` 中断位映射与 RM 矛盾（差异台账已登记），驱动按 RM 实现，中断语义待板测首验。待例程与板测后升级 ✅。

### HC32L110 bt

🧪 已编写待测试。`hc32-ddl-hal` 的 `bt.rs` 实现 BT `ddl_v1`（RM 9 章，TIM0/1/2）：模式 2 十六位自动重载（`new_periodic` 按周期自动选预分频+重载，`new_mode2` 手动指定）与模式 1 三十二位自由计数（`new_free32`）、8 档预分频（1/2/4/8/16/32/64/256，编码 7 为 /256 非 2⁷ 连续）、外部事件计数（`new_counter`，EXT 下降沿，输入频率须低于采样时钟 1/2，采样上限手册两处矛盾见差异台账）、门控输入（引脚/UART RX 经 GPIO_CTRL4 `tmx_gate_sel`，极性可选）、TOG/TOGN 翻转输出（Buzzer/UART 波特率）、溢出中断（CR.IE，NVIC #14–16）。构造收尾统一停表、清 TF（ICLR 写 0 清除）、关门控、清 TOG_EN（复位值 0x8 该位为 1）。HC32L110C6PA 的 `timer_blinky` 已链接（覆盖模式 2 周期定时：2 Hz 溢出自动选档 Div32/ARR=3036、启停、轮询 TF、ICLR 写 0 清除；500 ms 间隔由实测核对）。待板测后升级 ✅。

### HC32L110 lptim

🧪 已编写待测试。`hc32-ddl-hal` 的 `lptim.rs` 实现 LPTIM `ddl_v1`（RM 10 章）：PCLK/XTL/RCL 三种计数时钟（TCK_SEL，XTL/RCL 可在深度休眠继续计时）、模式 2 重载与模式 1 自由计数、外部事件计数、门控（GPIO_CTRL4 `tm3_gate_sel`）、TOG 翻转输出、溢出中断（NVIC #17）。`set_reload` 遵守 WT_FLAG 写同步（等待同步完成再写 ARR，带超时）；`period_to_reload` 无条件限制 ARR < 0xFFFC（RM 10.2 中断丢失限制，纯轮询极短周期可直写 ARR 绕开）。WT_FLAG 复位初值行为手册未说明（差异台账已登记，上板首验项）。HC32L110C6PA 的 `lptim_blink` 已链接（覆盖 PCLK 时基模式 2 定时：62 Hz 溢出（ARR=1020，同时验证 ARR≥0xFFFC 拒绝区边界）× 31 次软件分频得 1 Hz 闪烁；构造即首次 `set_reload` 等待 WT_FLAG，上电即闪 = 复位后自置 1 首验通过，LED 常灭 = 超时停机需回填台账）。待板测后升级 ✅。

### HC32L110 pca

🧪 已编写待测试。`hc32-ddl-hal` 的 `pca.rs` 实现 PCA `ddl_v1`（RM 11 章）：16 位时基（PCLK 32/16/8/4/2 分频、TIM0/TIM1 溢出、ECI 外部时钟八选一）+ 5 个捕获/比较通道——边沿捕获（上升/下降/任意沿，来源可选 UART RX 经 GPIO_CTRL2）、16 位软件定时器、高速输出（匹配翻转，CCAPO 控初值）、8 位 PWM（先 CCAPxL 后 CCAPxH 写入以触发 ECOM 自动副作用；运行中改占空比写 CCAPxH 由硬件周期边界装载避免毛刺；注意 duty 数值与高电平占比反向，PWM 频率 = 时基/256）。CCAPMx 整字写入用 Ccapm0 同构布局组装；`set_interrupt` 走按通道 modify 只动 CCIE。CF/CCF0–4 标志清除采用"目标位写 0、其余位写 1"（RM 11.4.4 写 0 清除语义）。时基溢出中断 CMOD.CFIE、通道中断 CCAPMx.CCIE，共用 NVIC #21。CIDL 空闲语义手册内部矛盾（差异台账），模块 4 WDT 模式不在本驱动范围。HC32L110C6PA 的 `pca_pwm` 已链接（覆盖 PCLK/4 时基 + CH0 8 位 PWM：≈3.9 kHz 输出到 P23（SEL=4），`enable_pwm` 首周期占空比 + `set_duty` 运行中改 CCAPxH 缓存装载，呼吸灯 12.5%~87.5% 往返；duty 反向语义在 README 与例程头注明）。捕获/软件定时器/高速输出路径待后续例程。待板测后升级 ✅。

### HC32L110 adt

🧪 已编写待测试。`hc32-ddl-hal` 的 `adt.rs` 实现 ADT `ddl_v1`（RM 12 章，TIM4/5/6 = ADT0/1/2）：锯齿波 A/三角波 A/三角波 B 波形模式、8 档计数时钟（1/2/4/8/16/64/256/1024，无 /32 档）、比较输出（`enable_output` 直写 GCMAR/GCMBR + 缓存 GCMCR/GCMDR 与 BENA/BENB，运行中 `set_compare` 走缓存无毛刺；起停电平与周期点动作固定为低，匹配点可选）、捕获输入（CHxA/CHxB/TIMTRIA–D 六种端口 × 升/降沿，配对边沿位同步清零避免切换残留；捕获值与缓存镜像双读取）、周期缓存（PERBR + BENP，`set_period` 直写 PERAR 保证首周期正确）、软件同步启停清零（SSTAR/SSTPR/SCLRR 三通道共用）、刹车输出配置（`BrakeCondition` 四类无效条件 + `BrakeOutput` 端口状态）。中断 ICONR.INTENA–D/OVF/UDF（NVIC #18–20），标志清除 9 个定义位全写 1 仅目标位写 0（RM 12.3.25）。三角波周期系数 2×(PERAR+1) 待板测（差异台账）。互补 PWM 死区（DCONR）与正交编码、硬件同步、展频未实现。HC32L110C6PA 的 `adt_pwm` 已链接（覆盖 ADT0 锯齿波 PWM：`new_pwm` 1 kHz 自动选档 Div1/PERAR=3999、`enable_output` 直写+缓存、`set_compare` 运行中改 GCMCR 溢出点装载，CHxA 输出到 P23（SEL=3），呼吸灯亮占比 10%~90% 往返）。三角波/捕获/软件同步路径待后续例程。待板测后升级 ✅。

### HC32L110 uart

🧪 已编写待测试。`hc32-ddl-hal` 的 `uart.rs` 实现 UART `ddl_v1`（RM 15 章，UART0/1）：Mode1（10 位异步）/Mode2（11 位固定波特率 (DBAUD+1)·PCLK/64）/Mode3（11 位可变波特率）阻塞收发，波特率由 TIM0（UART0）/TIM1（UART1）16 位自动重载 TOG 供给（CNT 与 ARR 同写装载值），Mode3 第 9 位支持软件奇偶校验（TB8/RB8）与多机通信（SM2 + SADDR/SADEN 地址识别）。阻塞发送"清 TI → 写 SBUF → 忙等 TI"（RM 15.8.2 发送无缓存）；接收轮询 RI 并检查 FE（ICR 目标位写 0、其余位写 1，写 0 清除写 1 无效，RM 15.9.6）。引脚复用经 `gpio::set_pin_af`（P01/P02/P14/P15/P23/P24/P27/P31/P35/P36，TX 输出/RX 输入），embedded-hal-nb 1.0 `serial::Read/Write`（`nb::Result`，未就绪返回 WouldBlock；Write 为阻塞语义）。Mode0 同步半双工未实现。HC32L110C6PA 的 `uart1_echo` 已链接（覆盖 UART1 Mode1 阻塞收发回环：P35 TXD/P36 RXD（SEL 1）、RCH 22.12 MHz 下 115200（TM=65530，实际 115208.33，+0.01%）、阻塞 read→write 回显；TOG_EN=0 下内部 tog1 供给波特率为差异台账待验证项）。待板测后升级 ✅。

### HC32L110 lpuart

🧪 已编写待测试。`hc32-ddl-hal` 的 `uart.rs` 同文件实现 LPUART `ddl_v1`（RM 16 章，单实例 0x4000_0200）：普通模式（LPMODE=0）与 UART 同构但波特率由 TIM2 TOG 供给（须开 BT2.CR.TOG_EN，RM 16.4.3 注；SCLK≠PCLK 的定时器模式因 TIM2 只能按 PCLK 计数而被拒绝，RM 9.4.4 CT=0，正确单位 RM 未说明）；低功耗模式（LPMODE=1）波特率固定档 `f_SCLK/(2^(7-PRS)·4)`、仅支持 Mode1/3、不占用定时器，DeepSleep 可收发。SCLK 可选 PCLK/XTL/RCL（SCON.SCLKSEL；RCL 档位读 RCL_CR.TRIM 区分 38.4k/32.768k 属未验证推断，RM 3.5.6 未说明映射，见差异台账）。收发序列、软件校验、多机通信与 UART 侧一致；发送有 1 帧缓存（ISR.TE，极性手册两处描述相反，差异台账）。引脚 P25/P26（20 脚封装另有 P33 RX/P34 TX）。HC32L110C6PA 的 `lpuart_echo` 已链接（覆盖 LPUART 普通模式 Mode1 阻塞收发回环：P26 TXD/P25 RXD（SEL 5）、SCLK=PCLK、RCH 22.12 MHz 下 115200（TIM2 占用并开 TOG_EN，TM=65530，实际 115208.33））。待板测后升级 ✅。

### HC32L110 adc

🧪 已编写待测试。`hc32-ddl-hal` 的 `adc/adc_v4.rs` 实现 ADC `ddl_v4`（RM 21 章，12 位 SAR，基址 0x4000_2400，对照 SDK `adc.c`；模块入口为 `adc/mod.rs`——接入 HC32L021 的 ADC `ddl_v2` 时从原单文件 `adc.rs` 拆出，L110 代码原样迁入，公开路径 `hc32_ddl_hal::adc` 不变）：单次转换（`read` 阻塞轮询 START 自清）、扫描/累加转换（`start_scan`，ADCCNT=count-1、AIN0~AIN7 位图——CR2 无 CH8EN、编码 11 Reserved 不开放，均按 RM 位表）、结果比较（`set_window`/`set_compare`，HT/LT 在 PAC 被误标只读，经寄存器指针旁路写入，差异台账已登记）、外部触发 TRIGS0/TRIGS1（32 源）、四标志共用 CR0.IE（NVIC #24）。访问副作用处理：RACC_CLR 读出恒 0（写 0 清累加器），全部 CR1 读-改-写强制该位写 1；ICLR 四位写 0 清除，统一"目标位写 0、其余写 1"（`start_scan` 只清 CONT_INTF）。构造要求持有 `Bgr` 并断言已使能（RM 24.1 注 3，含外部参考/AVCC 档）。温度换算 `temperature_millicelsius`（RM 21.9 定点公式，校准值地址 0x0010_0C34/0x0010_0C36）。HC32L110C6PA 的 `adc_read` 已链接（BGR 使能 + 30us 保守等待、P02 模拟端口作 AIN8、单次转换结果经 LED 短闪次数指示），`adc_temp` 已链接（BGR_EN+TS_EN、内部 2.5V 参考 + BUFEN=1 温度通道、flash 校准值换算，合理性 LED 指示；内部 2.5V 参考需 VCC ≥ 2.8V，RM 21.3）。扫描/累加/比较/外部触发路径待后续例程。待板测后升级 ✅。

### HC32L110 vc

🧪 已编写待测试。`hc32-ddl-hal` 的 `vc/vc_v2_1.rs` 实现 VC `ddl_v2_1`（RM 22 章，VC0/VC1 双比较器，NVIC #26/27；模块入口为 `vc/mod.rs`，接入 HC32L021 的 VC `ddl_v2_3` 时从原单文件 `vc.rs` 拆出，L110 代码原样迁入，公开路径 `hc32_ddl_hal::vc` 不变）：P/N 端输入选择（8 路外部 + N 端 64 阶分压/温度传感器/ADC 参考/VCAP，编码 10 RM 标 Reserved 不开放——SDK 的 BGR 1.2V 命名与手册不符，差异台账已登记）、迟滞与四档偏置（10/20uA 档需 VCC ≥ 2.8V 且手动使能 BGR，RM 22.6.1 注）、八档数字滤波（仅 FLTEN=1 生效）、中断三独立使能位（FALLING/RISING/LEVEL，SDK 强制三选一、驱动按 RM 开放组合）、16 位输出内部路由（TIM 门控/LPTIMER/PCA/TIM4~6 捕获/刹车，RM 22.6.4/22.6.5）与 VCx_OUT 引脚复用（P03/P31/P24/P32，封装门控；P31 与 SWCLK 复用需先 SWD_USE_IO）。门控 PERI_CLKEN.VC 位 17 与 LVD 共用；VC_IFR 标志写 0 清除、FILTER 位读滤波后电平（RM 22.6.6）。HC32L110C6PA 的 `vc_compare` 已链接（VC0：P 端 VCIN1/P25 模拟输入、N 端分压档 31 = 1/2 VCC（VCC 参考，RM 22.6.1/22.1）、1.2uA 偏置（不依赖 BGR）+ 450us 数字滤波、`output()` 轮询驱动 LED）。中断与输出路由/引脚输出路径待后续例程。待板测后升级 ✅。

### HC32L110 bgr

🧪 已编写待测试。`hc32-ddl-hal` 的 `bgr.rs` 实现 BGR `ddl_v1`（RM 24 章，整 IP 仅 BGR_CR：BGR_EN 位 0、TS_EN 位 1；寄存器表偏移 0x078 与 24.1 节/SDK 矛盾，按 0x000 处理，差异台账已登记）：门控与 ADC 共用 PERI_CLKEN.ADC 位 16（RM 24.1 注 1，构造时读-改-写开启）；使能后约 20us 稳定（24.1 注 2），VC 章 22.6.1 注另有 30us 说法，差异台账已登记，由应用保守等待。BGR 是 ADC（RM 24.1 注 3）与 VC 高偏置/内部参考输入（RM 22.3/22.6.1）的依赖，ADC 驱动构造时断言已使能。无独立例程，由 `adc_read`（BGR_EN 使能 + 稳定等待路径）与 `adc_temp`（TS_EN 温度传感器路径）覆盖。待板测后升级 ✅。

### HC32L13x gpio

🧪 已编写待测试。`hc32-ddl-hal`（feature `hc32l130e8pa`/`f8ua`/`j8ta`/`j8ua`、`hc32l136j8ta`/`k8ta`）在默认时钟（复位 RCH 4 MHz + 出厂 TRIM）下完整实现数字 GPIO（RM Rev2.50 第 6 章，对照 SDK `driver/src/gpio.c`）：寄存器后端 `gpio/gpio_v3_3.rs` 覆盖 PA–PD 的 DIR/IN/OUT/ADS/PU/PD/OD/DR 与逐引脚 `Pxy_SEL`，极性逐项核对 RM 6.3.1/表 6-1（PxDIR 1=输入、PxADS 1=模拟、PxPU/PxPD 1=使能、PxDR 1=低驱动、PxOUT 1=高电平）。`set_high`/`set_low` 使用本 IP 特有的位置位/位清零寄存器 PxBSET/PxBCLR（RM 6.5.1.21/22，W1 位）：整字只写目标引脚掩码、不触碰同端口其他引脚，对齐 SDK `Gpio_SetIO`/`Gpio_ClrIO`；输入电平从 PxIN 采样读，StatefulOutputPin 的 `is_set_high` 等从 PxOUT 锁存读回。输出构造沿用 SDK `Gpio_Init` 的写序（先写 OUT 锁存再切 DIR），保证启用输出瞬间锁存器已是调用方指定的初始电平。公开 API（`Flex`/`Input`/`Output`/`OutputOpenDrain` + embedded-hal 1.0 数字 trait）与 L110 共享入口。L130 与 L136 同属 HC32L13x 家族、共用上述寄存器布局（hc32-ddl-data peripheral-versions.csv 按 HC32L13x 系列键控）；六个料号的引脚单例按 DS Rev2.20 表 3-2 建立（TSSOP28 23 IO / QFN32 26 IO / LQFP48/QFN48 40 IO（L130 J8TA/J8UA 与 L136 J8TA 共用同一「48」列）/ LQFP64 56 IO 全引出，PC00~PC12、PD02/PD04/PD05 仅 64 脚发放），单例集合在编译期与逐端口期望位掩码（逐位取自表 3-2；32 脚 PA/PB 期望掩码 0xFFF4/0x08FB 与 SDK `_HidePinInit` 的 ADS 保留掩码互证；64 脚期望 [0xFFFF, 0xFFFF, 0xFFFF, 0x00FF]）比对，QFN32 曾误发放未引出的 PB10（审阅对照表 3-2 与 SDK 掩码发现，已限定到 LQFP48/QFN48/LQFP64 并由该校验防回归），未引出脚不发放且 `init()` 按 SDK `_HidePinInit` 掩码配为数字输入并上拉（64 脚封装无未引出 IO，SDK 64PIN 分支为空，无掩码动作），处理期间临时打开 PERI_CLKEN 位 28 门控、结束恢复原值。PD03/BOOT0 按引脚表发放（复位时为 ISP 采样脚）；PA13/PA14 默认为 SWD 调试脚，作 GPIO 需后续开放 SWD_USE_IO 开关。L130 四料号与 L136 两料号分别以临时 no_std 程序完成目标链接（`thumbv6m-none-eabi`，release）：默认 init → 输入采样 → 带初始电平输出 → 置位/清零 → 锁存读回，输入/输出引脚均取该封装实际引出脚，E8PA/F8UA/J8TA/J8UA 的输出脚分别选 PC15/PA15/PB15/PA15 覆盖位 15 掩码，L136 J8TA 选 PC13/PB15，K8TA 选仅 64 脚发放的 PC00/PD02 覆盖新引脚路径；反汇编核对 BSET/BCLR 写入为单目标位掩码（K8TA 为 PDBSET←0x0004，即 PD02 位）。同时全部 7 个 L110 与 6 个 L13x 料号通过单料号 `cargo check`，零料号/双料号有明确诊断。板级例程包 `examples/ddl/hc32l136-stk/`（HC32L136K8TA）已建立：`blinky` 覆盖 PD05 输出翻转、`button_led` 覆盖 PD04 输入与内部上拉（LED 高电平点亮、按键按下为低，取自 SDK `board_stkhc32l13x.h`），两者均通过 release 链接；板测状态：未板测，实测后升级 ✅。

### HC32L13x sysctrl

🧪 已编写待测试。`hc32-ddl-hal` 实现 SYSCTRL `ddl_v3_1` 完整时钟树（`clock/mod.rs` 公开类型 + `clock/l13x.rs` 切换流程 + `clock/sysctrl_v3_1.rs` 寄存器后端，RM Rev2.50 第 3 章，对照 SDK `driver/src/sysctrl.c` 与 `system_hc32l13x.c`）。默认路径：`init(Config::default())` 对齐厂商 `SystemInit`——装载 RCH 出厂校准 TRIM（flash 0x00100C08，4 MHz 档，RM 3.1.1/3.5.4）与 RCL 出厂校准 TRIM（flash 0x00100C22，32.768 kHz 档，RM 3.5.6，不开源），系统时钟保持复位默认 RCH 4 MHz、HCLK=PCLK=4 MHz（SYSCTRL0 复位值 0x0000_0001，RM 3.5.1），与 `clocks()` 快照一致。可配置路径：`Config::clock` 开放 RCH（4/8/16/22.12/24 MHz 出厂校准档，当前源时按 RM 3.2.2 方案 1 经 HCLK_PRS=7 逐级换频）、XTH（4~32 MHz 晶振或 PD00 旁路输入，稳定后软件延时 10 ms 以上，RM 3.2.4 Step7）、RCL（32.768/38.4 kHz）、XTL（晶振或 PC14 旁路输入，默认驱动 0b1010 + STARTUP=16384 按 DS 7.3.7.4 注 4）、PLL（参考源 RCH/XTH，输入 4~24 MHz、倍频 2~12、输出 8~48 MHz，自动配置 REFSEL/FRSEL/DIVN/FOSC/STARTUP=7，启动前置 BGR 使能并延时 20 us，RM 3.2.7/3.2.8）五源切换与 HCLK（/1~/128）、PCLK（/1~/8）分频；时钟源编码、寄存器字段、访问副作用（SYSCTRL2 解锁、PERI_CLKEN 门控、BGR 的 ADC 门控前置、FLASH BYPASS 关中断写序列）逐项核对手册一致。切换前后 FLASH_CR.WAIT 按新旧源较高频率/新源配置（>24 MHz 插 1 周期，RM 3.2/11.5）；PLL 只与 RCH/XTH 直接切换（RM 3.2），其他组合自动经参考源或 RCH 中转；重入时先离开 PLL（关 PLL+BGR）再配置，上次使能的 PLL 在本次 pll=None 时连同 BGR 关闭（RM 3.1.5、3.2.1 Step8）。通用外设门控 `enable_peripheral`/`is_peripheral_enabled` 覆盖 PERI_CLKEN 全部 30 个门控位（RM 3.5.9），PA01/PA02 经 GPIO CTRL1 输出 HCLK/PCLK 波形（RM 表 6-2、6.5.5.1）。独立审阅两轮：第一轮逐项核对通过，4 项修订（PLL/BGR 重入关闭、延时向上取整、PERI_CLKEN 复位注释、XTL 默认 STARTUP 按 DS 注 4 分系列取值 16384/4096）复核通过；手册未说明处（复位态直写 TRIM 时序、TRIM 改写后 STABLE 行为等）已登记差异台账 hc32l13x.md 并标注待板测。证据：六个 L13x 料号 `cargo check` 通过（另含 L110 回归）；板级例程包 `examples/ddl/hc32l136-stk/`（HC32L136K8TA）新增 `clock_div`（RCH 4 MHz、HCLK/2=2 MHz、PCLK/4=500 kHz，PA01/PA02 波形输出 + 频率断言）与 `pll_output`（RCH 4 MHz×12=48 MHz 无需外部晶振，PA01/PA02 波形输出 + 频率断言），连同既有 `blinky`/`button_led` 四个 ELF 均通过 `cargo build --locked --release --bins` 目标链接。板测状态：未板测，时钟波形频率、PLL 48 MHz 下 FLASH WAIT=1 取指稳定性与晶振起振待实测后升级 ✅。

### HC32L13x crc

🧪 已编写待测试。`hc32-ddl-hal`（feature `hc32l130e8pa`/`f8ua`/`j8ta`/`j8ua`、`hc32l136j8ta`/`k8ta`）的 `crc/`（入口 `crc/mod.rs` + 寄存器后端 `crc/crc_v2_1.rs`）实现 CRC `ddl_v2_1`（RM Rev2.50 第 23 章，基址 0x4002_0900，对照 SDK `driver/src/crc.c`）：CRC-16（x¹⁶+x¹²+x⁵+1，初值 0xFFFF）/CRC-32（0x04C1_1DB7，初值 0xFFFF_FFFF）经 `Algorithm` 选择（CR.CR，RM 23.5.2），构造 `Crc::new(p.CRC)` 开启 PERI_CLKEN.CRC 门控（RM 3.5.9 位 26）。覆盖范围：编码/校验两种模式（RM 23.4.1~23.4.4）、8/16/32 位写入「位宽一致、先低后高」（RM 23.3.3，与 L110 后端共用的 `feed_*`）、校验值按算法位宽追加（低字节在前，与 SDK 六个 `CRCx_Check*` 变体逐字节等价）、FLAG 读 CR 位 1。与 L110 `crc_ddl_v1` 的差异（v1 无控制寄存器、FLAG 在 RESULT 位 16）在模块文档标注；两版本公开路径一致，L110 后端 `crc/crc_v1.rs` 为原 `crc.rs` 原样迁移。差异台账新增两条：SDK `CRC16_Check32` 用 0xFFFFFFFF 初始化 RESULT（疑似 SDK 笔误，HAL 按 RM）；FLAG 判定机制与追加位宽手册未说明。独立审阅（只读 RM/SDK/PAC）逐项核对通过，1 项文档修订（PERI_RESET 章节引用 3.5.10→4.2.2）已改。证据：六个 L13x 料号 `cargo check` 通过（L110 七料号回归、零料号/双料号诊断不变）；板级例程包 `examples/ddl/hc32l136-stk/`（HC32L136K8TA）新增 `crc`（默认 RCH 4 MHz：编码与软件参考比对、正确值 FLAG=1、篡改 FLAG=0、三种位宽两算法 12 项一致、空序列初值；LED PD05 高电平点亮，失败按短闪 N=1~6 指示），连同既有四个例程均通过 `cargo build --locked --release --bins` 目标链接。板测状态：未板测，FLAG 判定机制与位序解读（不反转 = CRC-16/CCITT-FALSE、CRC-32/MPEG-2 去 xorout）待实测后升级 ✅。

### HC32L13x aes

🧪 已编写待测试。`hc32-ddl-hal`（feature 同上）的 `aes.rs` 实现 AES `ddl_v1`（RM Rev2.50 第 25 章，基址 0x4002_1400，对照 SDK `driver/src/aes.c`）：硬件 AES-128 分组加解密（仅 128 位密钥，RM 25.1.2），`Aes::new(p.AES)` 开启 PERI_CLKEN.AES 门控（RM 3.5.9 位 27）。覆盖范围：字接口 `encrypt`/`decrypt`（`[u32; 4]` 小端拼接，对应 RM 25.2.2/25.2.3 的 Data0..3/Key0..3）与字节接口 `encrypt_bytes`/`decrypt_bytes`（`[u8; 16]`）；写密钥与数据后 MODE+START 一次写入（RM 25.4.2 Step3/4 可同时），轮询 START 归零（硬件自清，RM 25.2.1 说明 1）后读回结果；运算中写忽略/读全 0 的约束经「先写后轮询再读」天然满足（RM 25.2.1 说明 2、25.2.2 说明 2/3）；仅 32 位访问、偏移 ≥0x40 触发异常（RM 25.3），驱动只按字访问上述寄存器。独立审阅（只读 RM/SDK/PAC）逐项核对通过，1 项文档修订（PERI_RESET 章节引用）已改；RM 25.4.4 已知答案向量（即 FIPS-197 附录 B）核对一致。证据：六个 L13x 料号 `cargo check` 通过；`examples/ddl/hc32l136-stk/` 新增 `aes`（RM 25.4.4 已知答案的加解密 + 字节接口往返，LED PD05 失败按短闪 N=1~3 指示），通过 release 链接。板测状态：未板测，216/286 周期运算时长（RM 25.5 表 25-3）与已知答案待实测后升级 ✅。

### HC32F420 gpio

🧩 已编写缺例程。`hc32-ddl-hal`（feature `hc32f420katb`）在默认时钟（复位 RCH 24 MHz 本振 6 分频——RCHCR 复位值 0x2、DIV 编码 0010 = /6——得 RCHCLKD 4 MHz）下实现数字 GPIO 的 `gpio/ddl_v3_1` 布局（RM Rev1.30 第 6 章，对照 SDK `driver/src/gpio.c`）：这是首个「一个 IP 对应多个独立端口实例」的接入——GPIOA~GPIOD 各为独立外设实例（0x4002_4000 起步进 0x400），寄存器后端 `gpio/gpio_v3_1.rs` 一份实现按 `PinId.port` 分发到对应 PAC 实例，各自走 SYSCTRL_AHB1EN 位 0~3 门控（`clock/sysctrl_v4.rs` 的 `enable_gpio(port)`），构建期由 build.rs 的 GPIO 实例表整体核对四实例的 `registers.kind/version` 及 SYSCTRL 依赖后统一发放 `gpio_ddl_v3_1`。极性与位操作逐项核对 RM 6.4：DIR 1=输入、ADS 1=模拟、AFRL/H 4 位 AFSEL（0=数字 GPIO，复用编号待后续驱动接入）、PUPD 单寄存器低 16 位 PU/高 16 位 PD（一次 RMW 同时写上下拉，互斥置位遵守「PU&PD 同 1 为上拉」注）、DRIVER 1=低驱动、OUT 锁存 1=高。`set_high`/`set_low` 使用 BSRR/BRR 专用写通道（W1 位，整字只写目标位掩码），输入从 IN 采样读，StatefulOutputPin 从 OUT 锁存读回；输出构造先写初值锁存再切 DIR。PD 端口仅实现位 0~3（RM 表 6-5 PD 寄存器复位值 0x0000_000F）。公共 API（`Flex`/`Input`/`Output`/`OutputOpenDrain` + embedded-hal 1.0 数字 trait、Drop/persist）与 L110/L13x 共享入口，`set_pin_af` 亦按端口门控后经 AFRL/H 写入。LQFP64（KATB）52 个 IO 全部引出（DS Rev1.20 表 4-1），引脚单例按表建立并在编译期与期望位掩码 [0xFFFF, 0xFFFF, 0xFFFF, 0x000F] 比对；专用脚不发或附条件说明：NRESET 不作为 GPIO 发放，PA13/PA14 复位默认 SWD 调试口（改 GPIO 需 CR1.SWDIO，开关待时钟模块接入后开放），PB11=BOOT0 按引脚表发放，PD00/PD01=XTH 晶振脚（接晶振须配模拟）。普通数字 GPIO 不依赖 GPIOAUX（该实例只承载 MCO/PCLK 分频输出与定时器 ETR/CAP 路由，RM 3.6），未接入。证据：编译 = `cargo check -p hc32-ddl-hal --target thumbv7em-none-eabi --features hc32f420katb` 通过（`__FPU_PRESENT=0` 软浮点目标），既有 13 个 L110/L13x 料号回归通过、零料号/双料号诊断不变；链接 = 临时 no_std 程序（cortex-m-rt `#[entry]` + `memory-x` + 标准 `link.x`）完成 `init(Config::default())` 后跨端口构造 PB10 上拉输入（GPIOB，AHB1EN 位 1）与 PA04 初值高输出（GPIOA，AHB1EN 位 0），覆盖输入采样、指定初值输出、置位/清零与锁存读回（含 embedded-hal trait 泛型调用），armv7e-m ELF（向量表 @0x0、.text 688 B、无 FPU 指令）且反汇编核对各寄存器地址与位掩码：RCHTRIM/RCLTRIM @0x4000_B824/B828 为字段宽 9/10 的 `bfi` 写入，AHB1EN @0x4000_B83C 按引脚端口置位 1/0，PB10 走 GPIOB 的 AFRL→AFRH(0x4002_4434)/ADS/PUPD(PU10 置 PD10 清)/DIR=1/IN 读，PA04 走 GPIOA 的 BSRR(0x4002_4028) 先写初值再 PUPD/OPENDRAIN/DRIVER、最后 DIR=0，循环内 OUT(0x4002_4020) 锁存读回 + BSRR/BRR 条件写。板测状态：未板测（无板），实测后升级 ✅。

### HC32F420 sysctrl

🧩 已编写缺例程。`hc32-ddl-hal` 实现 SYSCTRL `ddl_v4` 可配置时钟树（`clock/f420.rs` + `clock/sysctrl_v4.rs`）。`init(Config::default())` 保持原有行为：仅装载 RCL/RCH 出厂 TRIM，系统时钟为 RCH 24 MHz 经 DIV=6 得到的 RCHCLKD 4 MHz，HCLK=PCLK0=PCLK1=4 MHz。`Config { clock: Some(clock::Config { .. }) }` 开放 RCHCLKD、XTH、RCL、PLL 四源及 HCLK（/1~/512）、PCLK0/PCLK1（各 /1~/8）配置；RCH 支持 24/22.12 MHz 出厂校准档与全部 9 种 DIV 编码，RCL 支持 32.768/38.4 kHz 校准档，XTH 支持 8~32 MHz 晶振和 PD00 外部数字时钟输入。PLL 在写寄存器前校验 FIN=4~32 MHz（RCHCLKD 输入按 RM 3.2.5 收窄至 4~12 MHz）、FIN/DIVN=4~16 MHz、VCO=120~200 MHz、FOUT=15~84 MHz、MULM=2~63、DIVN=1~63，固定使用正常倍频输出（OEN=1、BYPASS=0）。切换前按新旧 HCLK 较高者提升 FLASH_WAIT，使用临时 HCLK 分频保证 RM 3.2 的“切换过程中 HCLK≤24 MHz”，重入时先离开并关闭旧 PLL 再恢复 TRIM，目标源稳定后切源、恢复最终分频并降低等待周期；CR0/CR2 的 CR3 解锁及 FLASH_WAIT 的 BYPASS 写序列均在临界区内完成，稳定等待带超时。XTH 晶振将 PD00/PD01 配为模拟，旁路将 PD00 配为数字输入、PD01 保持模拟并保持 GPIOD 门控。PLL 按 SDK 例程先开启 ADC0 BGR，借用 SysTick 以 HCLK 计时 20 µs（保存/恢复 CSR/RVR），再配置并使能 PLL；BGR 与 ADC0 门控保持开启。`clocks()` 与 `pclk1()` 在完成后同步更新。通用外设门控、MCO/PCLK 波形输出及 SWD 复用开关仍待对应驱动接入。证据：`cargo check -p hc32-ddl-hal --target thumbv7em-none-eabi --no-default-features --features hc32f420katb` 无警告通过；临时 no_std 最终链接程序使用 cortex-m-rt、memory.x 与 link.x，分别覆盖默认 4 MHz、RCH 24 MHz + PCLK0/PCLK1 分频、RCL 38.4 kHz、XTH 12 MHz 旁路、RCH→PLL 84 MHz + 双 APB 分频，五个 armv7e-m ELF 均在 release+LTO 下链接成功并包含对应频率断言。独立审阅按 RM Rev1.30、DS Rev1.20 与 SDK Rev1.3.1 核对通过，BGR 延时与重入 TRIM 顺序修订后复核通过。板测状态：未板测（无板），PLL 锁定、XTH 起振/旁路、FLASH_WAIT 边界及全排列重入仍需实测后升级 ✅。

### HC32L021 rtc

✅ 日历驱动 `rtc/ddl_v2_1` 已实现并通过独立审阅，支持 RCL 32.768 kHz、24 小时制、BCD 日期读写与运行时 WAIT/WAITF 同步。HC32L021C8PB 板包 `rtc_calendar` 覆盖跨日、闰年、平年、跨年、星期进位和运行时设时；release 目标链接，已在 HC32L021C8PB [板测通过](../examples/ddl/hc32l021-core/README.md#rtc-日历板测)。新版例程改用 RC48M 4 MHz 系统时钟并独立启用 RCL，增加同档重配和关闭 RCL 后返回错误的检查；release 链接并已板测通过。闹钟、中断、复位保持和计时精度未由例程验证。

### HC32L021 atim

✅ 模式 0 重载定时已测试。ATIM3 模式 0 支持 PCLK 预分频、16 位重载定时与溢出标志；依据 RM Rev1.20 第 12 章和 SDK Rev1.2.1 `atim3.c` 独立审阅通过。板包 `atim_blinky` 已通过 release 目标链接，[板上 PA12 采样到高低翻转](../examples/ddl/hc32l021-core/README.md#构建与板测状态)；预分频器重启相位手册未说明，精确首周期、中断、外部时钟和其他模式未验证。

### HC32L021 ctrim

✅ PCLK 定时已测试。`ctrim::LowPowerTimer` 支持 PCLK/RCL 时钟、2~32768 分频、下溢标志和中断使能；RM Rev1.20 第 10 章与 SDK Rev1.2.1 `ctrim.c` 独立审阅通过。旧版断言例程 `ctrim_timer` 已[板测](../examples/ddl/hc32l021-core/README.md#构建与板测状态)，覆盖 PCLK 下溢、停止和清标志。RCL、DeepSleep、中断路由、输出与校准未由此例程覆盖；首次装载和停止/重启相位手册未说明，精确周期待测。 改写后的 LED 闪烁例程板上采样到 PA12 高低翻转。

### HC32L021 gtim

✅ 内部定时已测试。`ctim::GeneralTimer` 独占 CTIM0/1，支持 PCLK 单次/连续定时及四通道内部比较配置，溢出标志与中断使能。独立对照 RM Rev1.20 第 11 章和 SDK Rev1.2.1 `gtim.c` 审阅通过。旧版断言例程 `gtim_basic` 已[板测](../examples/ddl/hc32l021-core/README.md#构建与板测状态)，覆盖 GTIM0/1 定时和比较寄存器配置回读；比较输出波形、外部引脚、捕获及中断路由未验证。手册未说明运行时修改比较配置的生效时机，精确周期和预分频器重启相位待测。 改写后的 LED 闪烁例程板上采样到 PA12 高低翻转。

### HC32L021 btim

✅ 已测试内部时钟基本定时。`ctim` 以 CTIM0/1 为独占单位开放 BTIM0~5 的内部时钟基本定时、单次和连续计数、溢出标志及中断使能。RM Rev1.20 第 11 章和 SDK Rev1.2.1 `btim.c` 独立审阅通过。旧版断言例程 `ctim_basic` 在 HC32L021C8PB 上验证六路单次溢出、自停、标志清除与连续模式停止，[实测记录](../examples/ddl/hc32l021-core/README.md#构建与板测状态)。预分频器停止/重启的相位手册未说明，精确周期待测；外部触发、级联、输出和中断路由未由此例程验证。 改写后的 LED 闪烁例程板上采样到 PA12 高低翻转。

### HC32L021 gpio

✅ 已测试（覆盖范围与剩余待测项见本条目末尾板测状态）。`hc32-ddl-hal`（feature `hc32l021b8ub`/`hc32l021c8pb`/`hc32l021c8ub`）实现 GPIO `ddl_v3_2` 布局（RM Rev1.20 第 7 章，对照 SDK `driver/src/gpio.c`），寄存器后端 `gpio/gpio_v3_2.rs` 只服务 PA 端口（基址 0x4002_0C00）：`PINxx_SEL.SEL`（3 位，0 = GPIO）、`DIR`（1 = 输入）、`IN`/`OUT`、`ADS`（1 = 模拟，复位值 0x0000_93FF）、`PU`（复位值 0x0000_6C00）、`OD`，写路径用只写 W1 的 `BSET`/`BCLR`（整字只写目标引脚掩码，不对 `OUT` 做读-改-写），输出构造先写初值锁存再切 `DIR`。公共 API（`Flex`/`Input`/`Output`/`OutputOpenDrain` + embedded-hal 1.0 数字 trait）与 L110/L13x/F420 共享入口 `gpio/mod.rs`。本布局的两处能力差异已在 `Drive`/`Pull` 文档与后端注释中标明：器件没有驱动能力寄存器（无 `PxDR`），`set_dr` 为空操作；没有下拉寄存器（只有 `PU`），`set_pull(Pull::Down)` 直接 panic（静默退化为浮空输入会误导硬件接线）。覆盖范围：

- 数字输入/推挽输出/开漏输出与内部上拉；PA00~PA09、PA12、PA15 复位默认为模拟端口，构造引脚时清对应 `ADS` 位；
- 引脚单例按封装发放（`peripherals/peripherals_l021.rs`，DS Rev1.20 第 3 章引脚表）：TSSOP20（C8PB）/QFN20（C8UB）全部 16 个 PA，QFN14（B8UB）仅 PA00/PA02/PA03/PA09/PA10/PA11/PA12/PA13/PA14 共 9 个，编译期与期望位掩码 0xFFFF / 0x7E0D 比对；
- **不发放 PB00**：它与 RESETB 复用（RM 7.1），RM 7.3.1 说明栏写明「PB00 固定为数字输入上拉状态」，RM 7.5.2 寄存器表也只有 `PBIN` 与四个中断寄存器（无 `PBDIR`/`PBOUT`/`PBADS`/`PBPU`/`PBOD`），硬件上无法作输出。上游 SVD 的 GPIOB 外设只列这几个寄存器，经核对与手册一致，属硬件真实情况而非数据缺失，因此未修改 SVD；
- GPIOAUX（`gpioaux/ddl_v1_3`，与 GPIOA 同基址）只承载端口辅助配置：HSI2C 电平选择与红外极性（`CTRL1`，RM 7.3.8）、TCLK 选择与分频（`CTRL2`）、CTIM/ATIM3 的 ETR 与捕获输入选择（`TIMES`/`TIMCPS`）、端口输入滤波（`FLTCFG`，RM 7.3.6）；本系列没有 MCO 输出。普通数字 GPIO 不依赖。现已提供 GPIOAUX 配置 API，例程 `gpioaux_tclk` 在 PA14 输出 HCLK/8，需示波器且会断开 SWD；尚未板测。

未覆盖：端口中断（HIE/LIE/RIE/FIE/STAT/ICLR）、复用功能编号 API（`PINxx_SEL` 的 AF1~AF7）、PA13/PA14 作 GPIO（需先置 `SYSCTRL1.SWD_USE_IO`，开关由 `clock::set_swd_pin_gpio` 提供）、PB00 输入。证据：三个料号 `cargo check --target thumbv6m-none-eabi` 无警告通过（L110/L13x/F420 回归通过，零料号/双料号诊断不变）；板级例程包 `examples/ddl/hc32l021-core/`（HC32L021C8PB）的 `blinky` 与 `blinky_rc48m48` 均通过 debug 与 release 链接（覆盖 PA12 低电平点亮的推挽输出与翻转）。独立审阅（只读 RM Rev1.20 / DS Rev1.20 / SDK Rev1.2.1 / PAC）核对位号、极性、复位值、`BSET`/`BCLR` 只写语义与「无 `PxDR`/无下拉寄存器」的判断，全部成立；第一轮提出的 3 项文档事实错误（DS 引脚表章号、PB00 描述的 RM 章号、GPIOAUX 误写 MCO）已修订，第二轮复核提出的复用表引用（改为 DS Rev1.20 表 3-2 端口复用表）与台账「模拟态写 OUT/BSET/BCLR」条目写序描述也已按实际代码改写（HAL 为 `set_level` → `set_sel(0)` → 清 `ADS` → `set_pull(None)` → `set_od(false)` → `set_dr` → 切 `DIR`，与 SDK `GPIO_Init` 的 `ADS`/`DIR` 先后相反）。板测状态（2026-12-05，HC32L021C8PB，probe-rs + SWD 读 `PA_OUT`）：PA12 的构造（清 `ADS`）、推挽输出、翻转与低电平点亮已由 `blinky`/`blinky_rc48m48` 及全部 `lpuart1_*` 例程在板上验证（LED 以约 1 Hz 翻转，SWD 读 bit12 逐次变化）；**待实测后升级 ✅**：「模拟端口状态下写 `OUT`/`BSET` 锁存是否更新」（RM 表 7-1 标 W 但未说明，本系列 12/16 脚复位即模拟，见差异台账）与「复位后端口是模拟态还是高阻输入」（RM 7.3.7 与 DS 3.2 说明栏表述不一致，见差异台账）。

### HC32L021 spi

✅ 已实现 `spi/ddl_v2_1` 8 位阻塞全双工主机与 `embedded-hal` SPI 总线接口。三个 HC32L021 料号交叉编译通过，板包全部例程 release 链接通过。`spi_no_wire` 在 HC32L021C8PB 上检查两帧发送完成状态通过，见[板测记录](../examples/ddl/hc32l021-core/README.md#构建与板测状态)；该测试不验证数据。`spi_loopback` 需 PA02 与 PA01 短接验证数据；错误后复位和复位时引脚状态待板测。

### HC32L021 gpioaux

🧪 已实现滤波时钟、IR 极性、定时器输入路由和 TCLK 输出配置；三个 HC32L021 料号交叉编译通过，板包 release 链接通过。`gpioaux_tclk` 输出 HCLK/8，需示波器验证，尚待板测；切换 PA14 会断开 SWD。滤波及定时器路由尚无板测。

### HC32L021 sysctrl

✅ 已测试（覆盖范围与剩余待测项见本条目末尾板测状态）。`hc32-ddl-hal`（feature 同上）实现 SYSCTRL `ddl_v2_3` 可配置时钟树（公开类型与切换流程 `clock/l021.rs` + 寄存器后端 `clock/sysctrl_v2_3.rs`，RM Rev1.20 第 6 章，对照 SDK `driver/src/sysctrl.c` 与 `mcu/common/system_hc32l021.c`）。本系列时钟模型与 L110/L13x/F420 差异过大（四源 RC48M/EXTH/RCL/XTL、无 PLL、只有一级 HCLK 分频、外设时钟等于 HCLK），因此公开类型独立放在 `clock/l021.rs` 并由 `clock/mod.rs` 以 `pub use l021::*` 导出，不复用 v2_2/v3_1 的 RCH/XTH/PLL 类型。覆盖范围：

- 默认路径 `init(Config::default())`：装载 RC48M 4 MHz 出厂校准字（flash 0x0010_07BC，整字写入 `RC48M_CR`，RM 6.6.5），系统时钟保持复位默认 RC48M 4 MHz、不分频（`SYSCTRL0` 复位值 0x0000_8001），HCLK = 4 MHz，与 `clocks()` 快照一致；
- 可配置路径 `Config { sys, rc48m, exth, rcl, xtl, hclk_pre }`：RC48M 四档（4/6/32/48 MHz，各有出厂校准字地址 0x0010_07BC/B8/B4/B0）、EXTH（PA11 外部有源时钟）、RCL（高性能/低功耗 × 32.768/38.4 kHz，校准字 0x0010_07A8/AC，低功耗档或入 `0x10000`）、XTL（32.768 kHz 晶振 PA06/PA07 模拟端口，或 PA07 的 EXTL 外部输入；`XTL_CR` 的 DRIVER/AMP_SEL/STARTUP 默认取复位值与 SDK 推荐值），HCLK 分频 /1~/128（`SYSCTRL0.HCLK_PRS`），最高 HCLK 48 MHz；
- 配置校验（超出器件规格或封装能力时立刻 panic，不静默接受）：EXTH 限 4~24 MHz（DS Rev1.20 表 5-10）、EXTL 外部输入限 1 Hz~1 MHz（DS 表 5-11）、XTL 晶振固定 32.768 kHz（RM 6.1.2.4、DS 表 5-12）、HCLK ≤ 48 MHz；XTL/EXTL 需要 PA06/PA07，QFN14（B8UB）不引出这两脚且 DS 表 1.1 列出其外部低速晶振为「-」，因此按封装直接拒绝（`peripherals::has_pa_pin`）；
- 切换流程按 RM 6.2.2.1：切换前按「旧 HCLK、新 HCLK、RC48M 中转频率经当前 `HCLK_PRS` 分频」三者最大值设置 `FLASH_CR.WAIT`（RM 4.2.2：≤24 MHz 为 0、24~48 MHz 为 1），装载并使能 RC48M 作为安全中转源，无条件先切回 RC48M 再切目标源，设置 `HCLK_PRS`，最后按新 HCLK 复位等待周期并关闭不再使用的源；`SYSCTRL0`/`SYSCTRL1` 的每次写入都先走 `SYSCTRL2` 的 0x5A5A/0xA5A5 解锁序列（RM 6.6.4）；
- 运行期单项开关：`set_wakeup_by_rc48m`（深度休眠唤醒后强制 RC48M）、`set_swd_pin_gpio`（PA13/PA14 改 GPIO）、`set_xtl_always_on`；外设门控 `enable_peripheral`/`is_peripheral_enabled` 覆盖两个门控寄存器的全部 15 个 RW 位（RM 6.6.9/6.6.10），只用读-改-写（复位值含置位的保留位）；
- 与手册/SDK 的差异处理：`set_flash_wait` 显式先开 `PERI_CLKEN0.FLASH` 门控（复位值 `0x8080_0000` 位 31 本就为 1，HAL 仍每次确保打开，不依赖复位态）；关闭 XTL 前先清 `SYSCTRL1.XTL_ALWAYS_ON`（复位为 1 时 `XTL_EN` 只可置位），且仅在 XTL/EXTL 确实使能时才动该位，避免默认初始化改变复位态；EXTL 旁路分支按「置 `EXTL_EN` + 清 `XTL_ALWAYS_ON` → 等 `XTL_CR.STABLE` → 最后清 `XTL_EN`」的顺序收尾（必须先解除 `XTL_ALWAYS_ON`，否则清 `XTL_EN` 无效）；写 `RCL_CR` 后按 6 个 RCL 周期补足加载间隔（RM 6.6.6）；换 RC48M 频率后重新等 `RC48M_CR.STABLE`（SDK 在 RC48M 已使能时跳过该等待）；`init_default` 有意不复现厂商 `SystemInit` 的 `FLASH_CR.RO = 1` 与 SysTick 配置。稳定等待超时按**源**区分并按等待期间的实际 HCLK 折算成轮询次数：RC48M/RCL 约 2 s，XTL/EXTL 约 5 s——DS Rev1.20 表 5-12 的 `T_start` 典型值高达 2000 ms（`STARTUP` 计数值只占其中一部分），原 2 s 对晶振路径不足；EXTH 无稳定标志不等待。

未覆盖：低功耗模式切换本身（WFI/DeepSleep 归后续 power 模块）、XTL 停振检测（`XTL_CR` 的 DETEN/DETTIME/DETIE/FAULT_STATE）、`RESET_FLAG` 复位原因查询、`DEBUG_ACTIVE`、`PERI_RESET0/1` 外设复位、CTRIM 校准。证据：三个料号 `cargo check --target thumbv6m-none-eabi` 无警告通过（L110/L13x/F420 回归同样零警告）；板级例程包 `examples/ddl/hc32l021-core/`（HC32L021C8PB）的 `blinky`（默认 4 MHz 路径 + HCLK 断言）与 `blinky_rc48m48`（RC48M 4 MHz → 48 MHz 切换 + `FLASH_CR.WAIT=1` + HCLK 断言）均通过 debug 与 release 链接。

审阅经过两轮独立审阅（审阅 agent 只读 RM Rev1.20 / DS Rev1.20 / SDK Rev1.2.1 / PAC 与待审代码，并反汇编核对 `set_flash_wait`、`enable_source`、`init` 的寄存器地址与写序列）。第一轮结论 PARTIAL：寄存器级未发现误用，提出的 3 项规格级缺陷（EXTH 频率范围、XTL/EXTL 频率无校验、B8UB 不支持 XTL 却开放）、2 项实现问题（稳定等待超时按循环次数计、`init` 无条件清 `XTL_ALWAYS_ON`）与 3 项文档事实错误（DS 引脚表章号、PB00 描述的 RM 章号、GPIOAUX 误写 MCO）已全部修订；重入 `init` 时首次 RC48M 等待的 HCLK 估计问题在修订时一并修正，等待与空转的周期数按 release 反汇编实测重新标定（RC48M/XTL 循环 7 周期、RCL 8 周期、`delay_cycles` 4 周期）。

第二轮复核结论 FAIL，其意见逐条独立核实后全部成立并已修订：N1（严重）XTL 稳定等待超时对晶振/EXTL 路径不足——DS 表 5-12 `T_start` 典型 2000 ms，原 2 s 不够，改为按源给超时；N2（严重）`PERI_CLKEN0` 复位值此前依据本仓库 RM markdown 转换稿读作 7 位 `0x8080000`，回原始 PDF p.61 与 `hc32-ddl-data/svd/HC32L021.svd` 核对均为 `0x80800000`（位 31 FLASH 门控复位为使能），注释与台账结论随之反转——**教训：本仓库 RM/DS 的 markdown 转换稿在十六进制复位值上会丢位（`SYSCTRL1` 同样由 `0x0000008` 丢成 PDF 的 `0x00000008`），涉及复位值必须回原始 PDF 或 SVD 核对**；N3/N4 修正 DS 复用表与 ANALOG 列的表号引用；N5 EXTL 旁路分支原先未先清 `XTL_ALWAYS_ON` 就清 `XTL_EN`（按 RM 6.6.3 位 3 语义清零无效），已改为先解除再等 STABLE 再清 `XTL_EN`；N6 台账「模拟态写 OUT/BSET/BCLR」条目的 HAL 处理栏按实际写序改写（`set_level` → `set_sel(0)` → 清 `ADS` → `set_pull(None)` → `set_od(false)` → `set_dr` → 切 `DIR`，与 SDK `GPIO_Init` 的 `ADS`/`DIR` 先后相反）。

差异台账 `docs/sdk-doc-discrepancies/hc32l021.md` 现登记 10 条（SDK 依赖复位默认开启的 FLASH 门控、XTL_ALWAYS_ON、RCL 加载间隔、SystemInit 的 RO/SysTick、markdown 转换稿丢位导致 PERI_CLKEN0 复位值误读、SDK 无条件 WAIT=1、SDK 换频未重新等 STABLE、DS 与 RM 端口复位态描述不一致、模拟态写 OUT 锁存手册未说明、XTL 起振时间由 `T_start` 决定）；其中 SystemInit 条目为「已确认（有意分歧）」、PERI_CLKEN0 复位值条目为「已确认（PDF + SVD 双源）」，其余标待验证。板测状态（2026-12-05，HC32L021C8PB，probe-rs）：复位默认 4 MHz 与 RC48M 4→48 MHz 切换（含 `FLASH_CR.WAIT=1`）已由 `blinky`/`blinky_rc48m48` 板测（用户目视约 1 Hz 闪烁 + SWD 读 PA_OUT 翻转；若切换未生效而延时按 48 MHz 计会慢约 12 倍，一眼可辨）；48 MHz 下的取指稳定性亦由全部 `lpuart1_*` 例程以 48 MHz 全速跑通佐证，`hsi2c_master_clock` 的 4/6/32/48 MHz（含 16 MHz 二分档）寄存器级速率复查同样板上通过。**待实测后升级 ✅**：写 `RC48M_CR` 后 STABLE 是否被硬件清零、XTL 起振（`T_start` 实测以校准 5 s 是否足够）与 EXTH/RCL/EXTL 路径（板无晶振，需外加时钟源）。

### HC32L021 lpuart

✅ 已测试（LPUART1 实例四例程板测通过，LPUART0 实例的 parity/dual 与线波形待补测，见本条目末尾板测状态）。`hc32-ddl-hal`（feature `hc32l021b8ub`/`hc32l021c8pb`/`hc32l021c8ub`）实现 LPUART `ddl_v4`（RM Rev1.20 第 15 章，入口 `src/lpuart.rs` + 寄存器后端 `src/lpuart/lpuart_v4.rs`）：本系列的波特率发生器在 LPUART 内部（`SCON.OVER` + `LPUART_SCNT`），不占用任何定时器，与 HC32L110 的 `lpuart/ddl_v1`（靠基本定时器 TOG）是不同 IP，故独立成模块。覆盖范围：

- 波特率：`f_SCLK / (4 × SCNT)`（RM 15.3.4），`OVER` 固定 4（RM 15.5.3 编码 0b10，与 SDK `LPUART_Init` 同），`SCNT` 取整带来的量化误差由 `baudrate()` 报告；目标波特率超出 `PCLK / 4` 或 `SCNT` 溢出 16 位时构造失败（`ConfigError::InvalidBaudrate`）；
- 帧格式：无校验为 Mode1（`SCON.SM = 0b01`，起始位 + 8 位数据 + 停止位，RM 15.3.3.3）；硬件偶/奇校验为 Mode3（`SM = 0b11`，第 9 位由 `SCON.B8CONT` 计算，RM 表 15-2）；停止位 1 / 1.5 / 2 位（`SCON.STOPBIT`，RM 15.5.3）；
- 阻塞收发：发送按「等 `TXE` → 写 `SBUF` → 等 `TC` → 清 `TC`」逐字节进行（RM 15.4.1 步骤 8~10，与 SDK `LPUART_TransmitPoll` 一致，不流水化）；接收按「等 `RC` → 读 `SBUF` → 快照 `FE`/`PE` → 清 `RC` 与错误标志」（RM 15.4.2 步骤 9~11），错误映射为 `Error::Frame` / `Error::Parity` / `Error::Timeout`；
- `embedded-hal-nb` 1.0 的 `serial::Read`/`Write`（`Write` 为阻塞语义）；
- 中断骨架：`bind_lpuart_v4_interrupt!` 宏生成 `on_rx_interrupt()`（读 `ISR` 快照、读出 `SBUF`、只清 `RC`/`FE`/`PE`）与 `on_tx_interrupt()`（只清 `TC`）两个入口；`ICR` 为写 0 清除、写 1 无效且读出恒 1 的只写寄存器（RM 15.5.7），因此宏显式写全 5 个清除位；`SCON` 的 `RCIE`/`TCIE`/`TXEIE`/`FEIE`/`PEIE` 开关由驱动提供（`enable_*_interrupt` / `disable_*_interrupt`）；
- 引脚：按 DS Rev1.20 表 3-2 端口复用表给出 `TxPin`/`RxPin` 的 AF 编号（LPUART0：TX = PA04(AF1)/PA07(AF6)/PA11(AF5)/PA14(AF5)，RX = PA03(AF1)/PA06(AF6)/PA10(AF5)/PA13(AF5)；LPUART1：TX = PA00(AF2)/PA01(AF1)/PA08(AF6)/PA15(AF5)，RX = PA02(AF1)/PA09(AF6)/PA12(AF5)）；RXD 默认打开内部上拉（RM 15.4.2 步骤 1）。

未覆盖：传输时钟 SCLK 只用 PCLK（`SCON.SCLKSEL = 0b00`），XTL/RCL 时钟源与 XTL 下的 9600/4800 波特率调制方式（`BSEL`/`MODU`）未实现；单线半双工（`SCON.HDSEL`）、硬件流控（`RTSEN`/`CTSEN`）、多机通讯地址识别（`ADRDET`/`SADDR`/`SADEN`）未实现；中断驱动的状态机与回调通道未实现（只有绑定骨架与中断开关，宏不向用户交付字节）；不做 DMA。

证据：三个料号 `cargo check --target thumbv6m-none-eabi` 无警告通过（L110/L13x/F420 回归同样零警告，零料号/双料号诊断不变）；板级例程包 `examples/ddl/hc32l021-core/`（HC32L021C8PB）现有 `lpuart1_echo`（48 MHz 下 115200/9600 两档轮询回环并逐字节断言、48 MHz 下的最低可用波特率边界 183/184 baud）、`lpuart1_stopbits`（1 / 1.5 / 2 位停止位）、`lpuart1_interrupt`（`bind_lpuart_v4_interrupt!` 绑定、`on_rx_interrupt` 与 `on_tx_interrupt` 清除位互不干扰的寄存器级断言、中断收发计数核对）、`lpuart1_frame_error`（芯片把 TXD 脚改配成开漏输出拉低、主机回敬模拟 break，断言 `ISR.FE` 置位、阻塞读返回 `Err(Frame)`、`ICR` 清除后 `FE` 归零，`FRAME_BYTE` 记录帧错误后 `SBUF` 的实际字节）、`lpuart0_parity`（Mode3 偶/奇组合矩阵，断言 `ISR.PE` 与 `Err(Parity)`）、`lpuart_dual`（LPUART0 115200 与 LPUART1 9600 并行、门控位与 `SCNT` 独立、交替收发互不串扰）。`lpuart1_*` 系列的回环对端是主机侧代理（板包 `uart_proxy.py`，经调试器 CDC 串口），LPUART1 实例的四个例程连同 `blinky`/`blinky_rc48m48`/`hsi2c_*` 共 13 个 ELF 均通过 `cargo build --bins` 与 `cargo build --locked --release --bins` 目标链接，仓库根 `cargo fmt --all -- --check` 通过。

审阅经过：驱动本身已通过两轮独立审阅（审阅 agent 只读 RM Rev1.20 / DS Rev1.20 / SDK Rev1.2.1 / PAC 与待审代码）。例程按 AGENTS.md 第 4 条只以上述手册、SDK 例程（`example/lpuart`）与定稿驱动代码为依据编写，不参考 STM32/Embassy 实现；例程与驱动之间发现的接口问题（宏生成的模块名与 `#[interrupt] fn <向量名>` 必然同名，见交付报告）按第 3 条流程报告，未改动驱动。

板测状态（2026-12-05，HC32L021C8PB，CherryUSB CMSIS-DAP + probe-rs，经调试器 CDC 代理回环，判定方式见板包 README）：**LPUART1 实例四例程 ✅**——`lpuart1_echo`（48 MHz 下 115384/9600 两档各 27 字节逐字节比对通过，含 48 MHz 边界 183 溢出/184 可配且 `baudrate()`=184）、`lpuart1_stopbits`（三档停止位回环各 16 字节全对，连发 0x00 共 12288 字节被代理丢弃）、`lpuart1_interrupt`（0x5A/0xA5 标志独立性 + 22 字节中断收发计数/异或 + `TC` 中断全对）、`lpuart1_frame_error`（连续 3 次通过：FE 置位→`Err(Frame)`→ICR 清除→`SBUF` 稳定→恢复后链路可用，`FRAME_BYTE` 实测 0x00 即 break 帧数据位全 0）。**待实测后升级 ✅**：停止位/波特率的实际线波形（示波器）、`lpuart0_parity`（Mode3 校验矩阵）与 `lpuart_dual`（双实例并行）——需补 PA10↔PA11 回环线或双 UART 交叉线；`RC`/`TC`/`FE`/`PE` 的清除独立性已由 `lpuart1_interrupt` 的寄存器级断言在板上覆盖。

### HC32L021 hsi2c

🧪 已编写待测试（`hsi2c_master_clock` 已板测，总线传输待从机实测）。`hc32-ddl-hal`（feature 同上）实现 HSI2C `ddl_v1`（RM Rev1.20 第 17 章，入口 `src/hsi2c.rs` + 寄存器后端 `src/hsi2c/hsi2c_v1.rs`，从机在 `src/hsi2c/slave.rs`）：主机侧为阻塞轮询传输并实现 `embedded-hal` 1.0 的 `I2c`（7 位与 10 位地址，`write`/`read`/`write_read`/`transaction`）；从机侧为单步/阻塞操作与 `SIER` 中断开关（2026-12-06 增补，见下）。覆盖范围：

- 传输序列：使能主机（`MCR.MEN = 1`）→ 等 `MSR.BBF = 0`（总线空闲）→ 清主机标志（`MSCR` 写 1 清除）→ `MTDR.CMD = 0b100` 生成（重复）START 并发送地址字节 → 逐字节写数据（`CMD = 0b000`）/ 下发接收命令（`CMD = 0b001`，`DATA = 字节数 - 1`）后从 `MRDR` 取数 → 末尾 `MTDR.CMD = 0b010` 发 STOP 并等 `MSR.SDF` → 按 RM 17.3.3.1「所有发送完成后应关闭 I2C 主机使能」清 `MCR.MEN`（RM 17.3.3.2：主机被禁用时发送缓冲区被持续清空，缓冲区空后 I2C 自动生成 STOP 条件——**关闭主机后总线上是否多出一个 STOP 待上板用逻辑分析仪核对**）；
- 方向切换：相邻操作方向不同时，同一条 `CMD = 0b100` 命令即产生重复 START（RM 17.5.11 的命令语义就是「生成（重复）START」），与 `embedded-hal` 的 `transaction` 契约一致；
- 地址：7 位按 `embedded-hal` 约定右对齐，线上字节为 `(地址 << 1) | R/W`；10 位按 I2C 标准（NXP UM10204 §3.1.11）发两字节编码，头字节 `0b1111_0_A9_A8_R`，10 位读的起始先发一次写方向地址再用重复 START 重发读头字节。**RM 17.5.11 的主机命令字只有 8 位 `DATA` 字段，手册没有描述主机的 10 位地址序列**，厂商 SDK 的主机接口（`HSI2C_MasterStart`）也只接受 8 位地址字节，故 10 位编码是按 I2C 标准推出的实现，尚未上板验证（已登记差异台账）；
- 空缓冲读：长度为 0 的读仍产生地址阶段；此时没有接收命令可下发，而 RM 17.3.3.2 指出「主机已启用且正忙、发送缓冲区为空、`AUTOSTOP` 被清除」会让主机把 SCL 持续拉低，因此驱动在长度为 0 的读组之后补发一条「接收并丢弃 1 字节」命令（`CMD = 0b011`），使发送缓冲区始终有命令、主机对该字节发 NACK 后再发 STOP；
- 时序：`t_SCL = (CLKHI + CLKLO + 2 + SCL_LATENCY) × 2^PRESCALE`（RM 表 17-1），在 `PRESCALE = 0..7` 中取与目标最接近的一档，并按 RM 表 17-3 校验 `CLKLO ≥ 3`、`CLKHI ≥ 1`、`SETHOLD ≥ 2`、`DATAVD ≥ 1` 且 `DATAVD ≤ CLKLO - SDA_LATENCY - 1`；四个字段各 6 位，超范围会被 PAC setter 静默截断，故推导阶段显式拒绝；实际速率由 `baudrate()` 报告；
- 错误：`MSR.ALF`→`Error::ArbitrationLost`、`MSR.NDF`→`Error::NoAcknowledge`、`MSR.FEF`→`Error::Buffer`、`MSR.PLTF`→`Error::PinLowTimeout`（仅在 `Config::pin_low` 非 0 时可能，此时同时置 `MCFGR1.TIMECFG` 使 SCL 与 SDA 都纳入监视，RM 17.3.3.5）、软件等待超时→`Error::Timeout`；出错时软件复位主机并重新下发时序（RM 17.3.3.5 要求用 `MCR.RST` 终止当前命令，RM 17.5.2 复位会清掉除 `MCR` 外的全部主机寄存器）；
- 引脚：SCL/SDA 按 DS Rev1.20 表 3-2 端口复用表配成**开漏输出**（RM 17.3.2：I2C 是线与总线，推挽输出会破坏线与语义），上拉电阻外接、驱动默认不使能内部上拉；PA02(SDA/AF7)、PA03(SDA/AF2)、PA10(SDA/AF6) 与 PA01(SCL/AF7)、PA04(SCL/AF2)、PA07(SCL/AF1)、PA11(SCL/AF6) 可选；
- `set_low_voltage_level`（`GPIO_CTRL1.HSI2C_LSEL`，RM 7.3.8）按 RM 的字面语义实现（置 1 时 HSI2C 与 GPIO 的输入都按低电压电平识别），与 DS Rev1.20 表 5-22 注 2「该电平识别特性仅用于 I2C 通信，与 GPIO 端口输入特性无关」的表述冲突（已登记差异台账）；
- 从机（`src/hsi2c/slave.rs`，2026-12-06 增补）：地址匹配覆盖 `SCR1.ADDRMODE` 全部八种编码、广播（`GCEN`）与 `ADDR0..=ADDR1` 范围（RM 17.5.18/17.5.23；范围端点位宽不一致或 `ADDR0 > ADDR1` 在构造期拒绝，RM 17.5.15 AM1F 说明）；时钟延展三点全开（`ADRSTALL`/`RXSTALL`/`TXDSTALL`，RM 17.3.4.3/17.5.18）下的单步操作 `listen`/`respond_to_read`/`respond_to_write`——读 `SASR`/读 `SRDR`/写 `STDR`/`SSCR` 清 RSF/SDF 各自释放对应延展，段边界以 `Finished(Stop/Restart)` 返回（RM 17.5.15/17.5.21/17.5.22/17.5.24）——以及阻塞汇总 `Transfer`（缓冲区用尽的丢弃/0xFF 填充计入 `extra`）；`SIER` 七路中断开关（RM 17.5.16），每路中断靠单步操作里的动作清标志；错误与阻塞超时恢复用 `SCR0.RST` 复位后重下 `SCR1`/`SCR2`/`SADDR` 并恢复 `SIER`（`Drop` 与主机构造在关从机时先写 `SIER = 0`，不依赖 `RST` 清 `SIER`）。访问副作用按手册执行：`SASR` 仅 `AVF = 1` 时读（RM 17.3.4.2）、`SRDR` 仅 `RDF = 1` 时读、`STDR` 仅 `TDF = 1` 时写（RM 17.5.21/17.5.22 说明）、`SCR1`/`SCR2`/`SADDR` 仅从机禁用时可改（RM 17.5.18/17.5.19/17.5.23 说明栏）、`STAR` 仅在从机禁用时写默认 ACK（RM 17.5.20 位描述第 2 条；与其说明栏「仅 ACKSTALL 时可写」的冲突已登记差异台账，按前者处理）。未实现：软件逐字节 ACK/NACK（`SCR1.ACKSTALL`）、SMBus 报警（`SCR1.SAEN`）、高速模式（`SCR1.HSMEN`）、`RXCFG`/`TXCFG`、低功耗唤醒、DMA。手册未说明、代码按假设处理的两点已登记差异台账：10 位地址/广播匹配的 `AVF`（与地址延展）置位时机假定在最后一个地址字节之后；`SCR0.RST` 的复位范围与延展释放可用（恢复路径不依赖其清掉哪些寄存器）。

未覆盖（主机侧）：中断驱动的状态机（`MIER` 与向量绑定）未实现，主机驱动为纯阻塞；高速模式（`MCCR1` 时序）未实现；数据匹配（`MDMR`/`MCFGR1.MATCFG`）未实现；总线空闲超时（`MCFGR2.BUSIDLE`）未启用。从机侧未覆盖清单见上文从机条目与 `slave` 模块文档。

证据：三个料号 `cargo check --target thumbv6m-none-eabi` 无警告通过（L110/L13x/F420 回归同样零警告）；板级例程包 `examples/ddl/hc32l021-core/`（HC32L021C8PB）新增 `hsi2c_master_rw`（7 位地址的 `write`/`read`/`write_read`/`transaction` 四类 API 与空读，100 kHz 与 400 kHz 两档与 `baudrate()` 比对，末尾单独一次事务后静默 3 s 供逻辑分析仪核对 STOP 波形）、`hsi2c_master_10bit`（10 位地址 0x2AA 的读写与「写向地址 + 重复 START + 读向头字节」两段序列）、`hsi2c_master_errors`（不应答→`Err(NoAcknowledge)`、总线被拉低且引脚低超时时→`Err(PinLowTimeout)`、引脚低超时关闭时→`Err(Timeout)`，并断言错误恢复后 `MSR.NDF`/`MSR.PLTF` 已清、`MCCR0` 时序已重新下发）、`hsi2c_master_clock`（RC48M 4/6/32/48 MHz 与 32 MHz 二分得 16 MHz 各档下复查 I2C 速率与 LPUART 波特率）、`hsi2c_lsel`（`GPIO_CTRL1.HSI2C_LSEL` 两种设置的寄存器位断言与交替事务）、`hsi2c_slave_self_loop`（**单实例自环**：同一实例 `main` 里跑阻塞主机、`HSI2C` 中断里经 `Mutex<RefCell<Option<Hsi2cSlave>>>` 推进从机——`Hsi2c::new` 关从机、`Hsi2cSlave::new` 关主机，故构造顺序必须主机在前、从机在后；覆盖 `write` 20 字节中断收齐比对、`read` 8 字节寄存器表发送比对、`write_read` 的重复 START 段边界（`Finished(Restart)` 后同一中断内经 `listen()` 接住新地址段）与全程从机错误计数为 0，只需 SCL/SDA 上拉、无需外部从机），连同既有例程共 13 个 ELF 均通过 `cargo build --bins` 与 `cargo build --locked --release --bins` 目标链接（release text 4944~5532 字节，无警告），仓库根 `cargo fmt --all -- --check` 通过；`hsi2c_slave_self_loop` 并入后重新以 `cargo build --bins --release` 链接全部例程零警告，新增例程 `rustfmt --check` 通过。

审阅经过：驱动本身已通过两轮独立审阅（审阅 agent 只读 RM Rev1.20 / DS Rev1.20 / SDK Rev1.2.1 / PAC 与待审代码）。从机驱动及配套的主机侧共用改动（`init_bus`/`set_hsi2c_lsel` 共用函数、`Hsi2c::new` 关从机一步）另经一轮独立审阅（审阅 agent 只读 RM Rev1.20/DS Rev1.20/SDK Rev1.2.1、差异台账与待审代码），8 项意见全部修订并复核通过：意见 1~4、6~8 为文档注释修正与 PAC 位号确认（PAC 位号与 RM PDF 位表、SDK 设备头 `hc32l021.h` 逐一一致，setter 按字段宽度静默截断的前提成立），意见 5 为硬件行为相关——`Drop` 与主机构造在关从机时先写 `SIER = 0`，封死「遗留状态标志 × 已使能中断」继续触发 HSI2C 中断（IRQ18）的窗口，差异台账「SCR0.RST 是否释放进行中的时钟延展」条目已同步。例程按 AGENTS.md 第 4 条只以上述手册、SDK 例程（`example/hsi2c`）与定稿驱动代码为依据编写，不参考 STM32/Embassy 实现；`hsi2c_slave_self_loop` 同样由审阅 agent 按该条编写。

板测状态（2026-12-05，HC32L021C8PB，probe-rs）：`hsi2c_master_clock` ✅——板上 3 s 内 LED 熄灭（断言全过），RC48M 4/6/32/48 MHz（含 32 MHz 二分 16 MHz）各档下 I2C 时序推导与 LPUART 波特率的寄存器级复查全部通过，佐证 MCCR 时序推导在全部时钟档位下成立。**其余待实测后升级 ✅**（需 I2C 上拉 + 0x50/0x2AA 从机或临时短接 SDA-GND）：重复 START 与 STOP 的实际线波形、**主机使能关闭（`MCR.MEN = 0`）后总线上是否多出一个 STOP（优先级最高）**、10 位地址的两段序列、SCL/SDA 的 VOL/VOH 与 3.3 V / 1.8 V 下的电平识别窗口（`HSI2C_LSEL` 与 DS 表 5-22 注 2 的冲突项）、总线上的实际 SCL 频率、`hsi2c_slave_self_loop` 的自环收发（从机单步 API、四路 `SIER` 中断清标志、重复 START 段边界与全零错误计数——只需 I2C 上拉，无需外部从机；同时可顺带核对差异台账中「AVF 置位时机」「SCR0.RST 释放延展」两条手册未说明项在 7 位地址场景下的行为）。

### HC32L021 adc

🧪 已编写待测试。`hc32-ddl-hal`（feature 同上）实现 ADC `ddl_v2`（RM Rev1.20 第 18 章，12 位 SAR，基址 0x4000_2400；模块入口 `src/adc/mod.rs` + 寄存器后端 `src/adc/adc_v2.rs`）：本系列只有 SQR 扫描一种转换方式（最多 4 个转换槽，每槽任选一路通道），没有 BGR 外设，与 HC32L110 的 `adc/ddl_v4`（单次/连续/累加/比较，依赖 BGR）是不同 IP；两种布局只共用入口里的 `ClockDiv`、`AinPin` 与 `AdcPeri`。覆盖范围：

- 序列：`Sequence<const N: usize>`（`N` = 1~4，越界在编译期被常量断言拒绝）按槽 0~N-1 给出通道，`SQR1.CNT = N - 1`；启动后先转换最高号槽（RM 18.3.3），结果落在 `SQRRESULTx`，下标即槽号；
- 通道：AIN0~AIN7（PA00/PA02/PA03/PA05/PA09/PA10/PA11/PA12，`Channel::Ain3`/PA05 只在 20 引脚封装引出，随 `hc32l021-20pin` 门控）、VCAP、AVCC/3；`AinPin` trait 把引脚单例映射到通道号；外部通道引脚须先经 `gpio::Flex::set_as_analog` 配成模拟端口；
- 配置：参考电压 AVCC / EXVREF（`CR0.REF`）、采样周期 2~127 个 ADCCLK 共 16 档（`CR0.SAM`，一次转换 = 采样周期 + 12 个 ADCCLK）、时钟分频 1/2/4/8（`CR0.CLKDIV`）、偏置电流（`CR0.IBSEL`，只开放 RM 允许的两档）；
- 启动与读取：`start()`（按 RM 18.4.1 步骤 9/10 先清 `SQRIF` 再写 `START = 1`，`START` 只写 1、从不写 0）、`is_busy()`（读 `SQRSTART.START`）、`is_complete()` / `clear_complete()`（`ICR` 写 0 清除）、`wait_complete()`（带超时轮询）、`result(slot)` / `read_results::<N>()`，以及一步到位的 `blocking_read(&Sequence<N>)` 与 `blocking_read_channel(Channel)`；`disable()` / `set_clock_div()`（以及 `Adc::new`）在转换进行中 panic（RM 18.5.2：`CLKDIV` 仅空闲可改、`EN` 建议空闲时关闭）；
- 时钟校验：`Adc::new` / `set_clock_div` / `set_sample_time` 在改动硬件之前校验 RM 18.5.2 的分频约束（HCLK 经分频得到时 `CLKDIV` 必须大于 1）与 DS Rev1.20 表 5-25 的 ADC 时钟范围 0.3~24 MHz、采样率下限 0.02 Msps，不满足返回 `ConfigError`（`ClockDivRequired` / `ClockOutOfRange` / `SampleRateTooLow`）且不改寄存器；与供电相关的上限（ADC 时钟 8/4 MHz、采样率 0.5/0.25 Msps）HAL 无从得知，由应用保证；
- 外部触发（RM 18.4.2）：`Trigger` 对应 `EXTTRIGGER` 的 8 个独热编码，`set_trigger` 整字段写入，选中触发源时按手册步骤一并置 `CR0.IE`、清完成标志；模块级中断开关 `set_interrupt_enabled`，NVIC 向量 `ADC`（中断号 24）由应用配置；
- 辅助：`clock()` / `sample_rate()`，`avcc_millivolts(vcap, avcc_div3)`（与厂商例程 `adc_scan_sqr_avcc` 同公式，由 VCAP 与 AVCC/3 读数反推 AVCC）。

未覆盖：中断驱动的状态机与回调（只有 `IE` 开关）；外部触发源自身的配置（定时器触发使能、引脚中断等，归各外设驱动）；DMA；低功耗模式下的转换。

证据：三个料号 `cargo check --target thumbv6m-none-eabi` 无警告通过（L110/L13x/F420 共 17 个料号逐个回归零警告，零料号/双料号诊断不变）；板包 `hc32l021-core` / `hc32l110-stk` / `hc32l136-stk` 的 `cargo build --locked --release --bins` 无警告；临时链接程序（不入库）覆盖全部公开 API（含三种 `ConfigError`）并在 release 下链接通过，`Sequence<0>` / `Sequence<5>` 在编译期被拒绝；反汇编核对 `CR0` 只做读-改-写（保留位的读出值不被改写）、`PERI_CLKEN0` 位 16、`SQR0` / `SQR1` / `SQRRESULTx` / `IFR` / `ICR` / `EXTTRIGGER` / `SQRSTART` 的访问偏移，以及 `set_trigger` 的「置 `IE` → 清标志 → 写触发源」顺序；`T_ADCSTART` 等待循环在板包 release / dev 档位均为 `nop` + 自减 + 跳转（每轮 4 个 HCLK 周期），延时按 2 倍余量折算。差异台账 `docs/sdk-doc-discrepancies/hc32l021.md` 新增 6 条 ADC 条目（启动前清标志、时钟校验、触发源编码、外部触发的 `IE`、SVD 的 `START` 访问属性、转换次数校验）。板包 `hc32l021-core` 新增 `adc_avcc`（无需接线：`configure_sequence` → `start` → `wait_complete` → `read_results` 手工流程跑 VCAP + AVCC/3 两槽，AVCC/3 码值、反推 AVCC 与 VCAP 理论码值三方核对，`clock()`/`sample_rate()` 断言）与 `adc_ain_pa03`（PA03↔AVCC 接线：`Flex::set_as_analog` + `AinPin` 通道断言 + 三槽 `blocking_read`，按码值 × AVCC ÷ 4095 换算并交叉核对，`blocking_read_channel` 复测），连同既有例程共 15 个 ELF 均通过 `cargo build --bins` 与 `cargo build --locked --release --bins` 目标链接（两例程 release text+rodata+data 2548 / 2700 字节，无警告），仓库根 `cargo fmt --all -- --check` 通过。

审阅经过：驱动本身已通过独立审阅（审阅 agent 只读 RM Rev1.20 / DS Rev1.20 / SDK Rev1.2.1 与待审代码，逐项核对寄存器位表、访问副作用、RM 18.4.1/18.4.2 流程、DS 引脚表与电气特性）。首轮提出并已修订三项：`ADC_CR0` 复位值 0x0004_2000 被误读为「位 14 保留位与 `REF` 置位」（实际置位的是位 18/13，即 SAM = 0b0010、IBSEL = 0b10、REF = 0 AVCC——4 处注释已按真实解码改写，台账中基于该误读的条目已撤销）、`T_ADCSTART` 延时在 HCLK < 1 MHz 时欠等待（折算改为单次除法，全时钟范围等待 ≥ 2×`T_ADCSTART`）、`configure_sequence` 缺转换中防护（已加空闲断言与 `# Panics` 文档）；复核通过后按 AGENTS.md 第 4 条编写板级例程（只以上述手册、SDK 例程 `example/adc` 与定稿驱动代码为依据，不参考 STM32/Embassy 实现）。

### HC32L021 iwdt

🧪 已编写待测试。`hc32-ddl-hal`（feature 同上）实现 IWDT `ddl_v1_2`（RM Rev1.20 第 14 章，独立 RC10K 时钟的 12 位递减看门狗，基址 0x4000_1000，模块 `src/iwdt.rs`；与 HC32L110 的 WDT `ddl_v1` 是不同 IP，后者一旦启动只能由复位结束，本 IP 支持键值停止后再启动，RM 14.3.6）。覆盖范围：

- 寄存器语义：`KR` 五组键值（0xCCCC 启动、0xAAAA 重载、依次 0x1234/0x5678 停止、0x5555 解锁 `CR`/`ARR`/`WINR` 写保护、其余值重新上锁，RM 14.5.2，KR 为只写寄存器）、`CR` 的 `PRS[2:0]`/`IE`/`ACTION`/`PAUSE`（RM 14.5.3 位 2:0/4/5/6）、`ARR`/`WINR` 12 位（复位值 0xFFF，RM 14.5.4/14.5.6 + SVD）、`SR` 的 `RUN`/`OV`/`WINRF`/`ARRF`/`CRF`（RM 14.5.5，`OV` 经整字写 0 清除，SDK `IWDT_OverFlagClear` 同）；
- 初始化序列（RM 14.4.1/14.4.2 与 SDK `IWDT_Init` 同序）：开 `PERI_CLKEN0.IWDT` 门控（RM 6.6.9 位 15）→ 0xCCCC 启动 → 0x5555 解锁（RM 14.3.7 要求启动后解锁）→ 等三个同步标志清零 → 写 `CR` → 写 `ARR`；窗口模式（`window < reload`）写 `WINR` 靠硬件自动重载收尾（RM 14.3.2/14.4.1 步骤 6~7），独立模式强制写 `WINR = 0xFFF`（保证 `WINR ≥ ARR` 的独立模式条件，RM 14.3.3）后等 `RUN` 再喂狗一次（RM 14.4.2 步骤 6）——`WINR` 写入隐含的自动重载被随后的显式喂狗覆盖；
- 溢出时间：`Config::timeout_millis()` 按 RM 表 14-1 的 (ARR + 1) 拍口径（与 SDK 例程注释的 ARR 拍口径相差一拍，差异台账已登记）、`Prescaler::tick_micros()` 按 0.1 ms × 分频口径；`reload`/`window` 12 位范围断言；
- 动作与查询：溢出复位（`RESET_FLAG.IWDT`，RM 6.6.8 位 3）或中断（`ACTION` 与 `IE` 同置，RM 14.3.4；NVIC #22，RM 8.2.5，ISR 用关联函数 `clear_overflow_flag` 写 `SR` = 0 清 `OV`）；`is_running`/`overflow_pending`/`stop`/`start`/`reset_caused_by_iwdt(clear)`（`RESET_FLAG` 位于 SYSCTRL 偏移 0x1C，其余复位标志为写 1 无效属性，读-改-写清 `IWDT` 位不影响它们）。

未覆盖：窗口模式的专用例程与喂狗时机演示（`Config::window` API 已实现）；中断模式例程与 `bind_interrupts` 风格绑定（NVIC 使能归应用）；DeepSleep 暂停（`pause_in_deepsleep`）的低功耗路径；本系列 `RESET_FLAG` 其余复位源的查询封装（归 sysctrl/clock 模块，见 `HC32L021 sysctrl` 未覆盖清单）。

证据：`cargo check -p hc32-ddl-hal --target thumbv6m-none-eabi --no-default-features --features hc32l021b8ub` 与 `--features hc32l021c8ub` 均通过（touch `src/iwdt.rs` 强制重编译，零警告）；板包 `examples/ddl/hc32l021-core` 的 `cargo build --bins --release` 通过并生成 `iwdt_reset` ELF（连同既有例程共 17 个）；仓库根与板包目录 `cargo fmt --all -- --check` 通过。门控接线核对：`peripheral-versions.csv` 与各 family yaml 中仅 HC32L021 的 IWDT 为 `iwdt/ddl_v1_2`（F420/A052/F052 为 `ddl_v1`、F002 为 `ddl_v1_1`、L12x 为 `ddl_v1_3`），`build.rs` 的 `(("iwdt", "ddl_v1_2"), …)` 条目不会在其他系列误开本模块；`lib.rs` 门控 cfg 集合与 lpuart/hsi2c/adc 等 L021 模块一致（`hc32l021` + `_chip-selected` + 版本 cfg + `sysctrl_ddl_v2_3` + `peri_iwdt`）。

审阅经过：独立审阅（只读 RM Rev1.20 / DS Rev1.20 / SDK Rev1.2.1 / PAC / SVD / 差异台账）逐项核对键值序列、CR/ARR/WINR/SR 位号与访问属性、复位值（SVD 与 RM 一致：`ARR`/`WINR` = 0xFFF、`RESET_FLAG` = 0x03）、PAC `write()` 从 0 起写的整字写路径、`KR` 只写不可读、NVIC #22、`PERI_CLKEN0` 位 15 与门控发放逻辑，全部成立。审阅提出 4 条文档级修订意见（不涉及硬件行为，无需交回复核），已由实现 agent 全部修订：① `reset_caused_by_iwdt` 文档改为「上电复位时 `RESET_FLAG` 复位值 0x03、其余复位类型下各标志状态手册未说明」（原「上电复位后其余位状态不定」与 RM 6.6.8 矛盾）；② 差异台账 IWDT 条目改写——RM 表 14-1 表头经回原始 PDF p.248 核对为 `ARR[11:0]=0xFFF`（正确），「0xFFFF」是本仓库 markdown 转换稿的转换误差而非 RM 笔误，并补充 SDK 例程注释的正确行号（`iwdt_reset/main.c:121`、`iwdt_int/main.c:99`）；③ `SYNC_TIMEOUT` 注释改按 RCL 32.768 kHz 系统时钟口径估算（约 18 s，结论不变）；④ 对「标志不清则中断持续触发」「门控关则寄存器不可写」「停止序列插入写入无效」三处手册未逐字说明的推断补标注，`timeout_millis` 补 Div4 小重载整数截断为 0 ms 的说明。板测状态：`iwdt_reset` 例程已编写待上板（无需接线，烧录即可观察两轮循环现象；溢出时长实测与 RC10K ±50% 偏差待记录）。

### HC32L021 flash

🧪 已编写待测试。`hc32-ddl-hal`（feature 同上）实现 FLASH `ddl_v1`（RM Rev1.20 第 4 章，紧凑型布局，基址 0x4002_0000；模块入口 `src/flash/mod.rs` + 寄存器后端 `src/flash/flash_v1.rs`，与 HC32L110 的 `ddl_v3` 共用公开 API——原单文件 `flash.rs` 在本次接入时拆分，L110 代码原样迁入 `flash/flash_v3.rs`，公开路径 `hc32_ddl_hal::flash` 不变）。覆盖范围：

- 编程与擦除：`write_u8`/`write_u16`/`write_u32`（RM 4.3.3 Byte/Half-word/Word 三种写法，半字 2 对齐、字 4 对齐违例在触碰硬件前返回 `Misaligned`，RM 4.1 硬件行为是 Hard Fault）、`erase_sector`（RM 4.3.1，512 B × 128 Sector）、`erase_chip`（RM 4.3.2，文档注明应从 RAM 执行——从 Flash 内执行会被硬件禁止）、embedded-storage 0.3 `ReadNorFlash`/`NorFlash`（READ_SIZE 1、WRITE_SIZE 1、ERASE_SIZE 512，`erase` 带扇区对齐与容量检查、`write` 逐字节编程）；
- 操作序（RM 4.3.1/4.3.2/4.3.3 步骤 1~8）：每操作等 BUSY → BYPASS 写序列设 `CR.OP`（回读校验、失败整组重试）→ 全片解锁 SLOCK0（0xFFFF_FFFF，RM 4.3.2 步骤 5 同值）→ 存储器映射写触发 → 等 BUSY → 收尾把 `CR.OP` 恢复为读模式 0b00（RM 4.4.2 深度睡眠要求，SDK 例程需应用手动恢复，HAL 代劳）并恢复全片加锁（0x0000_0000）；受保护寄存器（CR、SLOCK0）经 PRIMASK 临界区内 BYPASS 0x5A5A/0xA5A5 序列改写并回读校验（RM 4.2.3 步骤 4），ICLR/BYPASS 无需序列（RM 4.2.3 清单）；
- 保护：`protection()`/`set_protection()` 读写 SLOCK0 32 位位图（位 k 保护 Sector 4k~4k+3，复位值 0 全片保护、外设复位无效，RM 4.4.6）；`set_read_only` 全片只读 `CR.RO`（RM 4.2.3/4.3 注意——HAL init 有意不复现厂商 `SystemInit` 的 RO=1，驱动不自动解除/恢复 RO）；`protect_level()` 读 `FLASH_LOCK_ST` 的 Level0~3（RM 4.2.3 数据读出保护/4.4.7，等级由编程工具配置、软件只读）；
- 报警中断：`flag`/`clear_flag`/`enable_interrupt`——IFR.PC/PROT 与 CR.IE[5]/IE[6] 按 RM 位定义实现（SDK `flash.h` 宏注释互换、`FLASH_IntEnable`/`IntDisable` 单发不回读，差异台账已登记）；ICLR 用「目标位写 0、另一标志位写 1」整字写（RM 4.4.4 写 0 清除、写 1 无效、读出恒为 1）；中断向量 `pac::Interrupt::FLASH`（IRQ 30）；`enable_interrupt` 为非原子读-改-写，文档注明并发改写须调用方串行化（手册未说明并发语义）；
- 容量：读 RM 23.3.3 容量寄存器 0x0010_0760（`FLASHSIZE` = 0x0001_0000 即 64 KiB，DS Rev1.20 各料号一致）缓存为 `capacity()`，地址范围校验以此为准。

未覆盖：连续编程 `CR.CONTP`（RM 4.3.4，只能从 RAM 执行且期间禁止对 Flash 读）与深度休眠低功耗 `CR.DPSTB_EN`（复位即为 1）不在驱动范围；`erase_chip` 的 RAM 执行路径无例程（板级例程明确不做全片擦除，会擦掉运行中的程序）；报警中断到 NVIC 的实际路由待板测首验。

证据：`cargo check -p hc32-ddl-hal --target thumbv6m-none-eabi --features <料号>,rt` 复核通过零警告——hc32l021c8pb 与 hc32l110c6pa（flash 门控两种形态各一）、hc32l136k8ta 与 hc32f420katb（flash 不编译：L13x 的 `flash_ddl_v3_2`、F420 的 `flash_ddl_v2` 均无 DRIVER_BACKENDS 条目，cfg 不发放；实现方另记录 12 料号全过）；板包 `examples/ddl/hc32l021-core` 的 `cargo build --bins` 与 `cargo build --locked --release --bins` 通过并生成 `flash_erase_write` ELF（连同既有例程共 20 个）；仓库根与板包目录 `cargo fmt --all -- --check` 通过。门控接线核对：`build.rs` 的 `(("flash", "ddl_v1"), &["sysctrl_ddl_v2_3"])` 依赖 SYSCTRL——FLASH 门控在 PERI_CLKEN0 位 31（RM 6.6.9，复位值 0x8080_0000 位 31 = 1，SVD 实证），落点 `clock/l021.rs` 的 `PeripheralGate::Flash` → `PERI_CLKEN0.flash_en`；`lib.rs` 的 flash 模块按后端拆两条声明（`all(flash_ddl_v3, sysctrl_ddl_v2_2, peri_flash)` 与 `all(flash_ddl_v1, sysctrl_ddl_v2_3, peri_flash)`），把 sysctrl 后端 cfg 绑进门控——sysctrl cfg 的发放还要求 GPIO 等组合依赖齐全，从而保证 flash 模块依赖的 clock 模块（`PeripheralGate::Flash`/`enable_peripheral`）在发放 flash cfg 的型号上必然已编译（元数据级 DRIVER_BACKENDS 依赖核对不覆盖这一点）；现有芯片各只有一个 FLASH 实例，两条 cfg 不可能同时成立。

审阅经过：独立审阅（只读 RM Rev1.20 / DS Rev1.20 / SDK Rev1.2.1 / PAC `flash_ddl_v1.rs` 与 `hc32l021c8ub/pac.rs` / `HC32L021.svd` / 差异台账）逐项核对 CR/IFR/ICLR/BYPASS/SLOCK0/LOCK_ST 位表与访问属性、SVD 复位值（CR 0x200 → DPSTB_EN 复位为 1、RO 复位 0；SLOCK0 复位 0；ICLR 复位 0xF）、容量寄存器地址 0x0010_0760、操作序列与 RM 4.3.1/4.3.2/4.3.3 步骤 1~8 逐步对应、写序列三步之间无插入写（`interrupt::free` 只写 PRIMASK 内核寄存器、`Reg::modify` 只夹带目标寄存器读，RM 4.2.3 注意条款满足）、IE 位映射与 IRQ 30、PERI_CLKEN0 复位值与门控落点、L110 回归等价（对照 `git show HEAD:hc32-ddl-hal/src/flash.rs`：方法集合/签名/错误类型/trait 常量/SLOCK u16 语义/`configure_timing` 公式与 1~32 MHz 校验/容量寄存器 0x0010_0C70，`lock()`→`finish_op()` 对 ddl_v3 构建编译后等价），全部成立；差异台账 4 条 FLASH 条目的「HAL 处理」栏与代码逐条一致。审阅提出 5 条意见已全部修订并复核通过：① mod.rs 与台账对「SDK 擦写函数不触碰 SLOCK0」的表述更正（`FLASH_ChipErase` 自行全片解锁但不恢复，flash.c:551-554）；② L110 条目补回「CR.WAIT 由 clock 模块在时钟切换时管理（RM 7.5）」；③ lib.rs flash 门控按后端拆两条，封死「flash 发 cfg 而 clock 未编译」的构建缺口；④ `enable_interrupt` 补并发串行化注意；⑤ SDK 函数名改全名、`clear_flag` 文档补 ICLR 只写/读出恒为 1（RM 4.4.4）。板测状态：`flash_erase_write` 例程已编写待上板（无需接线，烧录即可观察；LED 熄灭 = 通过，失败短闪 N 次 = 步骤号；`CAPACITY`/`INIT_SLOCK`/`LEVEL`/`SLOCK_AFTER`/`FLAGS`/`STEP`/`PASS` 经 SWD 读 static 记录）。

### HC32L021 trng

🧪 已编写待测试。`hc32-ddl-hal`（feature 同上）实现 TRNG `ddl_v1`（RM Rev1.20 第 21 章，基址 0x4000_8C00；模块入口 `src/trng.rs`，对照 SDK `driver/src/trng.c` 与例程 `example/trng/trng_gen`）。覆盖范围：

- 时钟与单例：`Trng::new(peri)` 打开 `PERI_CLKEN0.TRNG`（位 18，RM 6 章；`clock::PeripheralGate::Trng`），并持有 `Peripherals.TRNG` 单例；
- 上电首次生成（RM 21.3.1）：开随机源 → `MODE.LOAD=1`、`FDBK=1`、`CNT=256 次` → `CR.RNG_RUN=1` 并等待硬件自清 → `LOAD=0`、`FDBK=0`、`CNT=64 次` → 再运行一次 → 关随机源；
- 后续生成（RM 21.3.2）：`generate` 重新开随机源，第一段 `LOAD=0`、`FDBK=1`、256 次，第二段 `FDBK=0`、64 次，完成后关随机源；
- 读取：`read_words()` 返回 `(DATA0, DATA1)`，`read_u64()` 按 `DATA1 << 32 | DATA0` 组合；`next_u64()` 生成后读取，`next_u32()` 取低 32 位；`is_busy()` 读 `CR.RNG_RUN`；
- 超时：`RNG_RUN` 自清按 1 s（`PollTimeout` 按 HCLK 折算轮询次数）等待，超时返回 `Error::Timeout`；与 SDK 固定 0xFFFF 次轮询的差异已登记差异台账。

未覆盖：任意 `MODE` 组合（`CNT` 各档、单独 `LOAD`/`FDBK`；`0b111` 手册标禁止设置）；随机数健康测试（NIST 等）与熵评估；`PERI_RESET0.TRNG` 外设复位与关闭时钟门控的省电路径；`DATA0`/`DATA1` 复位值未定义（RM 21.4.4/21.4.5 写作 0xXXXXXXXX），驱动只保证生成成功后读取。

证据：`cargo check -p hc32-ddl-hal --target thumbv6m-none-eabi --no-default-features --features hc32l021c8pb` 与 `--features hc32l021b8ub` 均通过（零警告）；板包 `examples/ddl/hc32l021-core` 的 `cargo build --bins --release` 通过并生成 `trng_read` ELF（连同既有例程共 20 个）；`cargo fmt --all -- --check` 通过。门控接线核对：`build.rs` 增加 `(("trng", "ddl_v1"), &["sysctrl_ddl_v2_3"])`，`lib.rs` 以 `hc32l021` + `_chip-selected` + `trng_ddl_v1` + `sysctrl_ddl_v2_3` + `peri_trng` 门控，`clock/l021.rs` 的 `PeripheralGate::Trng` → `PERI_CLKEN0.trng_en`。

板测状态：`trng_read` 例程已编写待上板（无需接线，烧录即可观察；LED 熄灭 = 通过。连续 8 组 64 位样本的健全性断言、`next_u64` 与 `read_u64` 一致性、`next_u32` 可用性；`SAMPLES_LO`/`SAMPLES_HI`、`OR_BITS_*`、`AND_BITS_*`、`PASS` 经 SWD 读 static 记录）。实际生成耗时与 1 s 超时预算是否充足待实测。

### HC32L021 vc

🧪 已编写待测试。`hc32-ddl-hal`（feature 同上）实现 VC `ddl_v2_3`（RM Rev1.20 第 19 章，VC0/VC1 双比较器，NVIC #26/27，基址 0x4000_2800；模块入口 `src/vc/mod.rs`，L021 后端 `src/vc/vc_v2_3.rs`，L110 后端 `src/vc/vc_v2_1.rs`）：每通道有 `VCx_CR0/CR1/CR2/SR`，另有 `VC_TRIM`，与 HC32L110 的 `vc/ddl_v2_1`（共享 `VC_CR`/`VC_IFR` + 每通道 `VCx_CR`/`VCx_OUT_CFG`）是不同 IP；两布局只共用入口里的 `VcPeri` 单例。覆盖范围：

- 输入：`InputP`/`InputN` 的 4 路外部通道、内置 64 阶分压输出、内核电压（VCORE），编码见 RM 19.4.3；保留编码与 SDK 的 NONE（0xF）不开放；
- 分压：`DividerConfig { enable, level }`，Vref 固定 AVCC，输出 = level/64 × AVCC（RM 19.4.2，与 L110 的 (level+1)/64 不同）；RM 注明 DIV/DIVEN 由 VC0/VC1 共用，`set_divider` 对两个 CR0 同步读-改-写；
- 迟滞与偏置：四档迟滞（无/10/20/30mV）、四档偏置功耗（低/中低/中/高，只影响响应速度，本系列无 BGR）；
- 数字滤波：`FilterConfig { time, clock, mode }`，时间为 2~4096 个滤波时钟周期（编码 12~15 硬件同为 4096，只开放编码 12），时钟 RC256K/PCLK，模式普通/滤峰/滤谷/滤刺（RM 19.3.3/19.4.3）；
- 中断：`InterruptMode` 的 FALLING/RISING/LEVEL 三个独立使能位（SDK 强制三选一，驱动按 RM 开放组合）与模块级 `IE`；NVIC 绑定归中断框架；
- 输出与联动：`OutputRouting` 含输出极性、ATIM3 REFCLR、ATIM3 刹车、窗口比较、ATIM3 空白窗口源（`BlankWindow` 三位 OCREF 掩码，RM 19.3.5~19.3.7/19.4.4）；`VCx_SR.FLTV` 轮询滤波后电平，`INTF` 写 0 清除；
- 引脚：`VcPin` 按比较器给出 `VC0`/`VC1` 通道号（VC0：PA00/PA02/PA08/PA15；VC1：PA01/PA03/PA10/PA12，其中 PA01/PA08/PA15 仅 20 引脚封装），`VcOutPin` 为 PA14（VC0_OUT）/PA15（VC1_OUT），SEL = 4（SDK `GPIO_AF4`；PA14 与 SWCLK 复用，需先 `clock::set_swd_pin_gpio(true)`）；
- 偏移微调：`VcChannel::set_trim` 写 `VC_TRIM.TRIM0/TRIM1`，校准值取自 Flash 0x001007C0~0x001007C3（按被比较电压相对 1/2 AVCC 选择，RM 19.4.6）；
- 门控：`PERI_CLKEN0.VC`（位 17，RM 6.6.9），构造时开启。

未覆盖：VC 触发 ADC / 定时器输入的完整联动例程（寄存器配置已开放 `ATIM3CLR`/`ATIMBK`/窗口/空白窗口，ATIM3 驱动本身尚未适配）；中断驱动的回调绑定；DeepSleep 下 VC 工作的低功耗路径；TRIM 校准值自动读取（由应用从 Flash 读出后传入）。

证据：`cargo check -p hc32-ddl-hal --target thumbv6m-none-eabi --no-default-features --features hc32l021c8pb`、`--features hc32l021b8ub` 与 `--features hc32l110c6pa` 均通过（零警告）；板包 `examples/ddl/hc32l021-core` 的 `cargo build --locked --bin vc_compare` 通过。门控接线核对：`build.rs` 增加 `(("vc", "ddl_v2_3"), &["gpio_ddl_v3_2", "sysctrl_ddl_v2_3"])`，`lib.rs` 以 `hc32l021` + `_chip-selected` + `vc_ddl_v2_3` + `gpio_ddl_v3_2` + `sysctrl_ddl_v2_3` + `peri_vc` 门控，`peripherals_l021.rs` 发放 `VC` 单例；L110 路径仅做文件搬迁，行为不变。差异台账 `docs/sdk-doc-discrepancies/hc32l021.md` 新增 3 条 VC 条目（DIV/DIVEN 共用、VC_TRIM 超出 SVD addressBlock、VC_TRIM 复位无效）。

板测状态：`vc_compare` 例程已编写待上板（PA00 接电位器滑动端或 0.2 V~AVCC−0.2 V 之间的电压；PA00 高于约 1/2 AVCC 时 LED 亮）。阈值位置、迟滞/滤波实际防抖效果与分压精度待实测记录。
