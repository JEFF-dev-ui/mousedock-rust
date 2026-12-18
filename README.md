<div align="center">

# MouseDock Rust

**极轻量原生 Windows 无线外设电量监视器 · 纯 Rust + Win32 + Direct2D 软件渲染**

**Ultra-lightweight native Windows battery monitor for wireless mice, keyboards, headsets & controllers**

[![Release](https://img.shields.io/github/v/release/JEFF-dev-ui/mousedock-rust?include_prereleases&style=flat-square&color=5E6AD2)](https://github.com/JEFF-dev-ui/mousedock-rust/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/JEFF-dev-ui/mousedock-rust/ci.yml?style=flat-square&label=CI)](https://github.com/JEFF-dev-ui/mousedock-rust/actions)
[![License: MIT](https://img.shields.io/badge/License-MIT-22C55E?style=flat-square)](LICENSE)
[![Binary Size](https://img.shields.io/badge/Single%20EXE-0.87%20MB-38BDF8?style=flat-square)](#性能对比)
[![Memory](https://img.shields.io/badge/Private%20RAM-~8%20MB-10B981?style=flat-square)](#性能对比)
[![Idle CPU](https://img.shields.io/badge/Idle%20CPU-0%25-8B5CF6?style=flat-square)](#性能对比)

[简体中文](#简体中文) · [English](#english) · [下载最新版 Releases](https://github.com/JEFF-dev-ui/mousedock-rust/releases)

</div>

---

<a id="简体中文"></a>
## 简体中文

厌倦了为了看一眼鼠标、键盘或耳机的电量，就得在后台常驻几百 MB 甚至上 GB 的官方全家桶驱动（G HUB / Synapse / Armoury Crate / iCUE / GG）？

**MouseDock Rust** 使用纯 **Rust + 原生 Win32 + Direct2D 软件渲染** 独立重构自 MIT 开源项目 [MouseDock](https://github.com/late-autumn-gif/mousedock)，**无需安装任何运行库或厂商驱动**，单个可执行文件不到 **0.9 MB**，静置 **0% CPU**、仅占 **~8 MB** 私有内存，即可在 Windows 10/11 任务栏实时优雅地展示 400+ 款无线外设电量，并自带鼠标 DPI 切档与耳机音频快捷控制。

### 性能对比

| 指标 | 常见厂商全家桶驱动 | .NET 10 / WPF 原版 | **MouseDock Rust (v2.0)** |
| :--- | :---: | :---: | :---: |
| 安装包 / 单文件体积 | 200 – 800 MB | ~65 – 120 MB | **0.87 MB（单文件免安装）** |
| 常驻私有内存 | 150 – 500 MB | 80 – 160 MB | **~8.2 MB** |
| 静置 CPU 占用 | 1% – 5% | ~0.5% | **0.0%（按需休眠定时器）** |
| GPU 显存 / 3D 驱动注入 | 高（Electron / Chromium） | D3D / WPF 合成 | **零 GPU 注入（纯软件 Direct2D）** |
| 运行依赖 | 庞大后台服务 | .NET 10 Runtime | **零外部依赖（开箱即用）** |

### 核心特性

- **现代任务栏液位胶囊（默认）**：
  - 彻底告别冗余进度条，采用**外设图标内自底向上渐变液位填充**（正常翡翠绿 / 充电天青流光 / 低电珊瑚红），自适应 Win11 浅色/深色任务栏。
  - 完整 **5 种任务栏停靠位置**（最左侧 / 图标左侧 / 图标右侧 / 托盘左侧 / **按住胶囊自由左右拖动**），自动避让居中应用图标与系统托盘。
  - 支持 **0%–100% 五档底板透明度**（`0%` 无底板纯透明融入任务栏仍保留隐形防穿透命中层，绝不误点任务栏）。
  - 按需 **60fps 阻尼微动效**（悬停渐变、滑动槽位高光、点击微缩回弹、充电呼吸流光），静止自动停止定时器确保 **0% 闲置 CPU**。
- **平滑上浮矢量 Flyout & 主题融合原生设置窗**：
  - 左键点击任务栏胶囊平滑上浮（210ms Cubic Ease-Out）矢量面板，一键切换样式、位置、透明度、4 套渐变主题（暮色蓝紫 / 深色薄荷 / 云雾浅色 / 冰雾磨砂）。
  - 原生设置窗接入 Win11 `DwmSetWindowAttribute` 标题栏主题无缝融合，支持设备隐藏、暂停识别、**自定义改名**、一键导出诊断报告与检查更新；关闭即销毁窗口，平时 **0 额外内存**。
- **实用外设控制工具（零额外依赖）**：
  - **鼠标 DPI 读写与快捷切档**：支持 Logitech HID++ `0x2201`、Razer Feature `0x85/0x05`、COMPX 17B，右键菜单 400–3200 DPI 一键切换。
  - **纯 Win32 WASAPI 音频 / 耳机控制**：自动识别耳机与默认播放/麦克风端点，右键一键调音量 ±10%、切换播放或麦克风静音。
  - **离线蓝牙自动过滤**：基于 Win32 `DEVPKEY_Aep_IsConnected` 精准过滤仅配对未连接的幽灵蓝牙设备。
- **绝不编造电量原则**：
  - 所有读数严格来自经校验的设备协议字节；休眠或未支持设备统一显示 `—`（或显式标灰的上次缓存值）；仅提供档位的设备（Xbox / Switch / 飞智）绝不伪造百分比；支持只读 **安全模式**。

### 支持的外设品牌与协议（400+ 款设备）

| 类别 | 已适配主流品牌与协议家族 |
| :--- | :--- |
| **无线鼠标** | Logitech (HID++ 2.0/4.2 & 初代 GPW 电压模型)、Razer (Feature 91B)、ASUS ROG (Standard / 8K / Omni)、SteelSeries (Aerox / Prime)、Finalmouse (ULX/SLX)、迈从 MCHOSE (A7 V2/V3/L7/A5)、VGN / VXE / ATK (蜻蜓 F1/F2/3/R1 SE+/Y2/X1/A9)、雷柏 Rapoo (VT3/VT3S/VT9 PRO)、英菲克 Inphic (IN6/IN9/FA60)、Pulsar (全系 55 PID + TenZ)、WLmouse (26 PID)、Lamzu、G-Wolves、Scyrox、VAXEE / ZYGEN (全系 11 款)、Glorious (Model O/D/2)、Endgame Gear (OP1w/XM2w 4K)、Ninjutso (Sora V2/V3)、Darmoshark、Waizowl、Hitscan、Keychron、NZXT、Cooler Master、Corsair (Bragi / SABRE v2)、HyperX (Pulsefire)、AJAZZ 黑爵、AUSDOM、DAREU 达尔优、Delux、Akko、Lofree Hypace、Xiaomi Gaming Mouse 2 等 |
| **无线键盘** | RK (R98Pro V2 / R75 / T98)、迈从 MCHOSE (K87 V3 / G98 V3 / G87 / G75 V2 / K99)、狼蛛 AULA (F75 / F87 / NOVA98 / F-NB98)、VGN / VXE / ATK (V98Pro V1–V4 / N75 / VXE75 / S99 / Neon75 / V75X / MAD60)、NuPhy (Air75/Halo75/WH80/Node 100 LP)、WOBKEY Rainy75 V2、ROG (Azoth / Falchion / Scope)、Razer (BlackWidow V3/V4 / DeathStalker V2 / Joro)、CHERRY (MX 3.0S / 8.2 / 8.3 / K63W)、Lofree 洛斐、黑爵 AJAZZ (AK980 / AK820 MAX / AK870 / AK992)、瓦尔基里 Valkyrie (VK75 / VK99)、PMO (WAVE 75 / Aurora 80 / P75)、Epomaker、MonsGeek、Meletrix Zoom、Alienware Pro、Corsair K65 PLUS、DAREU、狼途 Langtu、艾石头 IROK 等 |
| **无线耳机** | SteelSeries (Arctis 1/7/7+/9 & Nova 3P/5/7/Pro/Elite/GameBuds 全系)、HyperX (Cloud II/III/Alpha/Stinger 2/Flight/S)、Corsair (VOID/HS70/HS80/VIRTUOSO)、Logitech (G533/G325/G PRO X 2/G522/ASTRO A20 X & A50 Gen 3/4)、Razer (BlackShark V2/V3/V3 X/Barracuda/Nari/Kraken V4)、ASUS ROG (Strix Go 2.4/Cetra/Delta II/Pelta)、迈从 MCHOSE (V9 Pro/Turbo/X9)、ATK N9 V2、AULA G7/A7 Pro、XIBERIA、Fractal Scape、HECATE 等 |
| **游戏手柄** | Xbox / XInput (官方 4 档位)、Sony DualSense / DualSense Edge / DualShock 4 (USB & 蓝牙 IEEE CRC-32)、Nintendo Switch Pro / Joy-Con (真实 4 档位)、8BitDo、飞智 Vader 5 / Apex 5 (真实 5 档位)、北通鲲鹏 70、LeadJoy |
| **通用标准** | 标准 HID 电池 (`UsagePage 0x06 / 0x20`)、纯 Win32 BLE GATT (`0x180F/0x2A19`)、Windows 系统蓝牙电池属性 (`DEVPKEY_Bluetooth_Battery`，覆盖 AirPods / Sony / Bose 等) |

### 命令行 CLI 用法

```powershell
MouseDock.exe --detect         # 扫描全部在线无线外设并打印详细协议与电量
MouseDock.exe --battery        # 打印简洁电量摘要
MouseDock.exe --json           # 以 JSON 输出当前设备列表
MouseDock.exe --dpi            # 读取在线鼠标当前 DPI 与档位
MouseDock.exe --dpi-set 1600   # 设置在线鼠标为 1600 DPI 并回读确认
MouseDock.exe --audio          # 列出活跃音频播放/耳机/麦克风端点及音量
MouseDock.exe --volume 50      # 设置默认播放设备音量为 50%
MouseDock.exe --mute-mic       # 切换默认麦克风静音状态
MouseDock.exe --probe          # 输出脱敏 HID/蓝牙/DPI/音频诊断报告 JSON
MouseDock.exe --check-update   # 通过原生 WinHTTP 检查 GitHub 最新版本
```

### 从源码构建与本机自签名

```powershell
# 1. 运行测试并构建单文件 Release（需要 Rust stable-x86_64-pc-windows-gnu 或 msvc）
cargo test --offline
cargo build --release --locked

# 2. （可选）为本机自用签发本地自签名证书，消除当前电脑上的“未知发布者”弹窗
powershell -ExecutionPolicy Bypass -File .\scripts\sign-local.ps1
```

构建产物位于 `target/release/MouseDock.exe`。

---

<a id="english"></a>
## English

Tired of running 300 MB+ vendor suites (G HUB, Synapse, Armoury Crate, iCUE, GG) just to check your wireless mouse, keyboard, or headset battery?

**MouseDock Rust** is an ultra-lightweight native Windows 10/11 battery monitor written purely in **Rust + Win32 + Direct2D software rendering** (independently refactored from the MIT-licensed [MouseDock](https://github.com/late-autumn-gif/mousedock)):

- **0.87 MB single portable `.exe`**, **~8.2 MB private RAM**, **0% idle CPU**, zero GPU driver injection, zero external runtime dependencies.
- **Modern Liquid-Fill Taskbar Capsule**: Bottom-up liquid-fill vector device glyphs (mouse, keyboard, headset, controller), 5 taskbar anchor positions + free click-and-drag repositioning, adjustable `0%–100%` capsule background opacity with full click-through protection, on-demand 60fps micro-animations, and a slide-up vector Flyout panel.
- **400+ Wireless Peripherals**: Wide 2.4G HID, wired, native Win32 BLE GATT (`0x180F/0x2A19`), Windows Bluetooth system battery (`DEVPKEY_Bluetooth_Battery` with disconnected-device filtering via `DEVPKEY_Aep_IsConnected`), and XInput support across Logitech, Razer, ASUS ROG, SteelSeries, HyperX, Corsair, VGN/VXE/ATK, MCHOSE, Rapoo, Inphic, Pulsar, WLmouse, Lamzu, VAXEE, Glorious, Endgame Gear, NuPhy, WOBKEY Rainy75, CHERRY, Lofree, Sony DualSense/DS4, Nintendo Switch, 8BitDo, Flydigi, Beitong, and more.
- **Built-In Utilities**: Mouse DPI read/switch (Logitech HID++ `0x2201`, Razer, COMPX), pure Win32 WASAPI volume & mic mute control, custom device renaming, sanitized diagnostics export (`--probe`), and zero-bloat WinHTTP GitHub update checker (`--check-update`).
- **Honest Readings Only**: Never fabricates battery percentages or charging flags from unverified bytes; unknown or sleeping devices show `—`. 100% local, zero telemetry, runs as standard user (`asInvoker`).

### Build from Source

```powershell
cargo test
cargo build --release --locked
```

---

## Code Signing Policy

Transparent GitHub Actions CI/Release build pipelines and code-signing governance are documented in [CODE_SIGNING_POLICY.md](CODE_SIGNING_POLICY.md).
Unsigned community preview builds currently ship with verified `SHA256SUMS.txt` checksums (and an optional local self-signing helper `scripts/sign-local.ps1` for personal use). Once the repository establishes broader community adoption, we plan to apply for free open-source code signing through [SignPath Foundation](https://signpath.org/).

## License

Licensed under the [MIT License](LICENSE). Inspired by and independently refactored from the open-source MIT project [MouseDock](https://github.com/late-autumn-gif/mousedock).
