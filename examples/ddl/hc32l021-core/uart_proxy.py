#!/usr/bin/env python3
"""主机侧 UART 回环代理，配合 HC32L021 板级例程通过调试器 CDC 串口运行。

配套 `lpuart1_*` 系列例程（PA01/PA02 接调试器串口，板上无回环线）。
需要 pyserial（`pip install pyserial`）；串口设备名按实际调试器修改
下面的 `PORT`。用法与各模式对应的例程见模块内注释。

用法: uart_proxy.py <mode>
  mode = echo       lpuart0_echo：115200 回环完一段报文后切 9600 再回环
  mode = stopbits   lpuart0_stopbits：固定 115200，丢弃 0x00（连发段不回环）
  mode = interrupt  lpuart0_interrupt：固定 115200，全部字节回环
  mode = frameerr   lpuart0_frame_error：回环首个 0x3C 后主动注入一次 break
"""
import fcntl
import sys
import termios
import time

import serial

PORT = "/dev/cu.usbmodem84102"
# PCLK = 48 MHz 时驱动量化后的实际波特率（RM 15.3.4，SCNT 只能取整）：
# 目标 115200 → SCNT=104 → 实际 115384（+0.16%）；目标 9600 → SCNT=1250 →
# 实际 9600（无误差）。主机按实际值采样。
BAUD_115200 = 115384
BAUD_9600 = 9600

ECHO_PATTERN = b"HC32L021 LPUART1 loopback\r\n"


def log(msg):
    print(f"[{time.monotonic():.3f}] {msg}", flush=True)


def open_port(baud):
    ser = serial.Serial(None, baud, timeout=0.01, write_timeout=1.0)
    ser.port = PORT
    ser.open()
    ser.reset_input_buffer()
    return ser


def mode_echo():
    ser = open_port(BAUD_115200)
    log("echo: 111111(标称115200) 回环开始")
    got = bytearray()
    while len(got) < len(ECHO_PATTERN):
        data = ser.read(64)
        if data:
            got += data
            ser.write(data)
            ser.flush()
            log(f"115200 echo {data!r} ({len(got)}/{len(ECHO_PATTERN)})")
    log("echo: 报文回环完成，立即切 9615")
    ser.baudrate = BAUD_9600
    log("echo: 9615(标称9600) 回环开始")
    got = bytearray()
    while len(got) < len(ECHO_PATTERN):
        data = ser.read(64)
        if data:
            got += data
            ser.write(data)
            ser.flush()
            log(f"9600 echo {data!r} ({len(got)}/{len(ECHO_PATTERN)})")
    log("echo: 全部完成")
    ser.close()


def mode_stopbits():
    ser = open_port(BAUD_115200)
    log("stopbits: 115384 回环开始（丢弃 0x00）")
    dropped = 0
    echoed = 0
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        data = ser.read(256)
        if not data:
            continue
        for b in data:
            if b == 0x00:
                dropped += 1
            else:
                ser.write(bytes([b]))
                echoed += 1
        ser.flush()
        if dropped and dropped % 1024 < 16:
            log(f"stopbits: 已丢弃 {dropped} 个 0x00，已回环 {echoed} 字节")
    log(f"stopbits: 结束（丢弃 {dropped}，回环 {echoed}）")
    ser.close()


def mode_interrupt():
    ser = open_port(BAUD_115200)
    log("interrupt: 115384 回环开始")
    total = 0
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline and total < 40:
        data = ser.read(64)
        if data:
            ser.write(data)
            ser.flush()
            total += len(data)
            log(f"interrupt echo {data!r} (累计 {total})")
    log(f"interrupt: 结束（累计回环 {total} 字节）")
    ser.close()


def mode_frameerr():
    ser = open_port(BAUD_115200)
    log("frameerr: 等待首个 0x3C")
    # 1) 回环第一段 0x3C（确认通路）。
    while True:
        data = ser.read(16)
        if 0x3C in data:
            ser.write(bytes([0x3C]))
            ser.flush()
            log("frameerr: 已回环 0x3C")
            break
    # 2) flush 后立即降波特率连发两个 0x00 模拟 break：9600 baud 下
    #    每个字节约 0.94 ms 低电平（9 个低位），合计约 2 ms，对
    #    115384 采样相当于 20+ 帧的 break，FE 必置位。AppleUSBACM 不
    #    支持 TIOCSBRK ioctl（Errno 25），tcsendbreak 在 macOS 上又
    #    有 ~400 ms 固定延迟，降波特率法是唯一可控手段。芯片恢复
    #    阶段的 0x3C 在回显后约 6.5 ms 才发出，这里恢复 115384 后
    #    剩余余量约 3 ms。
    ser.baudrate = 9600
    ser.write(b"\x00\x00")
    ser.flush()
    # 各留 10 ms：确保 9600 的低位真正发完、恢复的 SET_LINE_CODING
    # 在适配器上稳定生效。芯片侧已把重建推迟到回显后 50 ms。
    time.sleep(0.010)
    ser.baudrate = BAUD_115200
    time.sleep(0.010)
    log("frameerr: 已注入 break（9600 baud 两个 0x00），恢复回环模式")
    # 3) 恢复阶段再回环一次 0x3C。
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline:
        data = ser.read(16)
        if 0x3C in data:
            ser.write(bytes([0x3C]))
            ser.flush()
            log("frameerr: 恢复阶段回环 0x3C 完成")
            break
    # 4) 静默等待（LED 显示阶段约 6 s），把剩余字节读完再退出。
    time.sleep(8)
    leftover = ser.read(256)
    log(f"frameerr: 结束，剩余字节 {leftover!r}")
    ser.close()


if __name__ == "__main__":
    {
        "echo": mode_echo,
        "stopbits": mode_stopbits,
        "interrupt": mode_interrupt,
        "frameerr": mode_frameerr,
    }[sys.argv[1]]()
