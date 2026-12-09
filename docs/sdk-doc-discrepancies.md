# HC32 手册与 SDK 差异记录

每项差异使用“芯片系列 · 外设 · 差异主题”作标题，按以下字段登记。

| 字段 | 记录内容 |
| --- | --- |
| 适用范围 | DDL 或 LL、芯片型号、涉及的 IP 版本（如已知） |
| 手册依据 | DS、UM 或 RM 的文件名、修订版、章节或表号，以及手册描述的行为 |
| SDK 依据 | SDK 包及版本、文件路径、函数或宏名，以及代码实际执行的行为 |
| HAL 处理 | 受影响的驱动和代码位置、采用的行为、选择依据及影响 |
| 验证状态 | 待验证或已确认；记录勘误出处或实测板卡、方法、结果和日期 |

条目按芯片系列拆分到 `docs/sdk-doc-discrepancies/` 下的文件。新增条目时写入对应系列文件，并同步更新下表的条目数和条目清单。

| 系列 | 文件 | 条目数 |
| --- | --- | --- |
| HC32L110 | [hc32l110.md](sdk-doc-discrepancies/hc32l110.md) | 36 |
| HC32L13x | [hc32l13x.md](sdk-doc-discrepancies/hc32l13x.md) | 9 |
| HC32L021 | [hc32l021.md](sdk-doc-discrepancies/hc32l021.md) | 43 |
| HC32F420 | [hc32f420.md](sdk-doc-discrepancies/hc32f420.md) | 4 |

## HC32L110

- GPIO · SDK 设备头文件缺少 CTRL0 寄存器
- GPIO · SVD 将中断使能与清除寄存器标注为只读
- SYSCTRL · SVD 的 PERI_CLKEN 复位值与手册不符
- SYSCTRL · RM 解锁键“0x5A5”笔误
- SYSCTRL · XTH 晶振频率范围 DS 与 RM 不一致
- SYSCTRL · XTH/XTL 晶振 DRIVER 推荐编码 DS 与 RM 字段级描述不一致
- SYSCTRL · XTH 8MHz 晶振驱动档边界（审阅修订项）
- SYSCTRL · RM 要求 XTH 稳定后软件延时 10ms，SDK 未做
- SYSCTRL · RCL 频率档位的 TRIM 位 9 语义手册未说明
- SYSCTRL · SDK 的 SysTick CLK_SEL“RCH”枚举语义与 RM 不一致
- SYSCTRL · SDK 使能晶振时固定写 DRIVER=0xF，与手册推荐值不符
- SYSCTRL · 时钟故障检测位 CLOCK_FT_EN 手册位表缺描述
- SYSCTRL · XTL 外部输入频率范围 DS 与 RM 不一致
- WDT · WOV=8 档溢出时间标称值可疑
- CRC · FLAG 判定机制与校验值追加位序手册未说明
- BT · 外部计数输入采样上限两处描述不一致
- LPTIM · WT_FLAG 复位初值与置位时序手册未说明
- PCA · CMOD.CIDL 空闲模式语义手册内部矛盾
- ADT · 三角波周期系数手册未给出公式
- LPUART · ISR.TE 语义两处描述相反
- UART/LPUART · SDK 引脚宏附带上下拉而手册未要求
- LPUART · 波特率计算 SDK 无四舍五入且手册表与公式偶有偏差
- UART · UART0/1 波特率互联是否受 TOG_EN 门控手册未说明
- UART · FE 与 RI/TI 的并发关系手册未说明
- UART · RCL 38.4k/32.768k 档位的 TRIM 判别手册未提供
- FLASH · SDK 中断标志/使能位映射与 RM 矛盾
- FLASH · SDK Flash_Init 对 WAIT 的设置比 RM 更保守
- ADC · 上游数据将 ADC_HT/ADC_LT 误标为只读
- ADC · RM 21.4 "12 路通道" 与模块简介/SEL 位表矛盾
- ADC · SDK 通道枚举含 Vref1P2（编码 11）而 RM 标 Reserved
- BGR · RM 第 24 章寄存器表偏移与 24.1 节及 SDK 矛盾
- BGR · BGR 稳定时间 20us 与 30us 两处描述不一致
- VC · SDK N_SEL 输入编码标签与 RM 位表不符
- VC · RM 22.6.1 位表 VC0_HYS_SEL 区间笔误
- FLASH · SDK Flash_Init 频档表与 RM 表 7-1 在 24 MHz 不一致
- ADC · 参考电压切换后的稳定时间手册未说明

## HC32L13x

- GPIO · SDK _HidePinInit 行内注释与掩码不符
- SYSCTRL · RCH 为当前时钟源时直写 TRIM 的时序手册未说明
- SYSCTRL · SDK SystemInit 不等待 RCH STABLE
- SYSCTRL · SDK RCH 换频接口未执行手册逐级序列
- SYSCTRL · XTH 晶振频率下限 DS 与 RM 不一致
- SYSCTRL · SDK 晶振默认驱动档与手册推荐值不符
- SYSCTRL · SDK PLL 例程在 48 MHz 设置 2 个 FLASH 等待周期
- CRC · SDK CRC16_Check32 用 CRC-32 初值初始化 RESULT
- CRC · FLAG 判定机制与校验值追加位宽手册未说明

## HC32F420

- SYSCTRL · SystemInit 整字写 RCHTRIM/RCLTRIM 覆盖保留位
- GPIO · RM 自身 GPIO_PUPD 复位值两处不一致
- SYSCTRL · SDK 要求 PLL 启动前额外开启 ADC0 BGR
- FLASH · DS 的 24 MHz 测试条件与 RM 等待周期边界不同

## HC32L021

- SYSCTRL · SDK 依赖复位默认开启的 FLASH 门控写 FLASH 配置寄存器
- SYSCTRL · SYSCTRL1.XTL_ALWAYS_ON 复位为 1，SDK 关闭 XTL 时未先解除
- SYSCTRL · RCL 校准值加载间隔手册有要求，SDK 未保证
- SYSCTRL · 厂商 SystemInit 置 FLASH_CR.RO=1 并配置 SysTick，HAL 默认初始化不复现
- SYSCTRL · RM markdown 转换稿丢一位导致 PERI_CLKEN0 复位值误读
- SYSCTRL · SDK 切换时钟前无条件置 FLASH 等待周期为 1
- SYSCTRL · SDK 换 RC48M 频率后未重新等待 STABLE
- GPIO · DS 与 RM 对端口复位状态的描述不一致
- GPIO · 模拟端口状态下写 OUT/BSET/BCLR 是否更新锁存，手册未说明
- SYSCTRL · XTL 起振时间由 DS 表 5-12 的 T_start 决定，远大于 STARTUP 计数值
- GPIO · 端口复用表首列表头写作 AF0，与 Pxy_SEL 的编码定义相差一位
- LPUART · RM 要求初始化时清 ICR 标志，SDK 的 LPUART_Init 未清
- LPUART · RM 未说明 ISR.TC 在新帧开始时是否由硬件清零
- HSI2C · 手册未描述主机的 10 位地址序列，SDK 主机接口只支持 8 位地址字节
- HSI2C · SDK 主机波特率算法不校验 RM 表 17-3 的时序下限
- HSI2C · RM 表 17-3 的上限约束与表 17-4 的示例配置内部不一致
- HSI2C · RM 要求发送完成后关闭主机使能，SDK 的主机传输路径未关闭
- GPIO · RM 7.3.8 与 DS 表 5-22 注 2 对 HSI2C_LSEL 作用范围的表述冲突
- HSI2C · RM 17.5.6 的 MCFGR1 位表漏列 TIMECFG/RDMO/MATCFG 三个字段
- HSI2C · SDK 用 MSR 整字写 MSCR 清标志，依赖两寄存器保留位同号的未定义行为
- HSI2C · RM 17.5.20 的 STAR 可写时机与 SDK 接收溢出时的 NACK 写入不一致
- HSI2C · 手册未完整说明从机地址匹配的标志置位时机（广播地址与 10 位地址的 AVF）
- HSI2C · 主机读结束时「已发送字节数」的口径依赖 TDF 的置位时机，手册未说明双缓冲的影响
- HSI2C · SDK 从机时序参数注释的单位与寄存器定义不符
- HSI2C · SDK 用 SSR 整字写 SSCR 清从机标志，依赖保留位同号的未定义行为
- HSI2C · SCR0.RST 是否释放进行中的时钟延展，手册未说明
- ADC · RM 要求每次启动前清除 SQRIF，SDK 的 ADC_SqrStart 与轮询例程未清
- ADC · SDK 不校验 ADC 时钟的分频约束、频率范围与采样率下限
- ADC · SDK 把外部触发源当位掩码读写，RM 定义为单选编码
- ADC · RM 的外部触发流程含 IE = 1，未说明 IE = 0 时触发是否有效
- ADC · SVD 将 SQRSTART.START 标为只写，RM 定义为可读
- ADC · RM 要求转换次数与通道数一致且不超过 4，SDK 的 u32SqrCount 未校验
- IWDT · 溢出时间口径：RM 表 14-1 隐含 (ARR+1) 拍而 SDK 注释按 ARR 拍计；另 markdown 转换稿表头多一个 F
- FLASH · SDK flash.h 的中断使能/标志宏注释与 RM 位定义写反
- FLASH · RM 擦写步骤要求解锁目标 Sector，SDK 页擦除/编程不触碰 SLOCK0、全片擦除解锁后不恢复，均不恢复 OP
- FLASH · RM 写序列步骤 4 要求回读校验，SDK 的 FLASH_IntEnable/IntDisable 单发不校验
- FLASH · SDK 编程函数逐项回读校验并以返回值报错，HAL 不逐项校验、以 IFR 报警标志暴露失败
- TRNG · RM 未给出生成耗时与超时，SDK 用固定 0xFFFF 次轮询
- TRNG · DATA0/DATA1 复位值未定义，SVD 标为 0
- TRNG · 后续生成首段反馈异或：RM 要求 FDBK=1，SDK 写 0
- VC · DIV/DIVEN 在每通道 CR0 中重复，但 RM 注明由 VC0/VC1 共用
- VC · VC_TRIM 位于 0x20，超出 SVD addressBlock 的 0x20 大小
- VC · VC_TRIM 外设复位无效，须由软件写入 Flash 校准值
