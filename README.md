# MouseDock Rust

[English](#english) | [简体中文](#简体中文)

---

<a id="简体中文"></a>
## 简体中文

**MouseDock Rust** 是一款专为 Windows 10/11 设计的极轻量无线外设电量监视工具（纯 Rust + 原生 Win32 + Direct2D 软件渲染），支持鼠标、键盘、耳机与无线手柄的实时电量与充电状态展示。

本项目基于原版 MIT 开源项目 [MouseDock](https://github.com/late-autumn-gif/mousedock) 独立重构，彻底移除 `.NET` 运行时与高内存大图资源，专注极简、稳定与低开销体验：

- **极致轻量化**：单文件独立 `MouseDock.exe` 仅 **~0.5 MB**（495 KB），常驻私有内存约 **5–12 MB**，闲置 CPU 接近 **0%**，零 GPU 驱动注入、零输入法 DLL 注入。
- **现代任务栏胶囊与多形态展示**：
  - **任务栏胶囊（默认）**：自适应 Windows 11 浅色/深色任务栏的一体化圆角胶囊，自带清晰点击范围与悬停高亮（绝不穿透点到任务栏），左键/右键单击即可在胶囊正上方弹出外设概览与快捷菜单；支持一键切换「现代胶囊 / 环内数字 / 迷你卡片」及滚轮缩放（50%–150%）。
  - **悬浮卡片 / 迷你卡片 / 屏幕右侧边缘 / 仅系统托盘**：4 套纯矢量渐变主题（暮色蓝紫、深色薄荷、云雾浅色、冰雾磨砂），支持多设备独立托盘图标（最多 4 个）与低电量/充满电系统通知。
  - **按需销毁原生设置窗口**：纯矢量自绘设置界面，关闭即释放资源，平时零额外内存占用。
- **安全可信的硬件电量采集**：
  - 支持 2.4G HID 接收器与有线外设（标准 HID 电池、Logitech HID++、Razer、ROG Omni、SteelSeries、COMPX 17B、VGN F1、AULA F75、RealTek/MCHOSE、Finalmouse、VGN Neon75 等）、纯 Win32 BLE GATT（`0x180F`/`0x2A19`）、Windows 系统蓝牙电量属性（`DEVPKEY_Bluetooth_Battery`）以及 XInput 手柄官方 4 档位电量。
  - **绝不编造电量**：仅展示经校验的真实读数，未支持或休眠无应答时统一显示 `—`（或明确标记已过期缓存）。
  - 支持只读 **安全模式**（不向设备发送主动厂商查询帧）。
- **命令行支持**：支持 `--detect`、`--battery`、`--json`、`--safe` 用于脚本查询与诊断。

### 从源码构建

需要 Rust（`stable-x86_64-pc-windows-gnu` 或 `stable-x86_64-pc-windows-msvc`）：

```powershell
cargo test
cargo build --release
```

构建产物位于 `target/release/MouseDock.exe`。

---

<a id="english"></a>
## English

**MouseDock Rust** is an ultra-lightweight native Windows 10/11 battery monitor for wireless peripherals (mice, keyboards, headsets, and controllers), written purely in **Rust** using Win32 and **Direct2D software rendering**.

- **Tiny Footprint**: Single standalone `MouseDock.exe` (~0.5 MB), ~5–12 MB private RAM, ~0% idle CPU, zero GPU driver injection, zero IME DLL injection.
- **Native Taskbar Capsule & Vector Surfaces**:
  - **Taskbar Capsule (default)**: Adaptive light/dark rounded taskbar pill with full hit-test bounds (no accidental clicks falling through to the taskbar), hover highlight, and left/right-click quick menu anchored right above the capsule. Also supports Ring, Mini Card, Floating Dock, Screen Edge, and Tray-Only modes with 4 vector themes.
  - **On-Demand Settings Window**: Native vector settings window that is destroyed on close for zero idle memory overhead.
- **Accurate, Honest Battery Reading**:
  - Reads verified battery levels via HID (Standard HID, Logitech HID++, Razer, ROG Omni, SteelSeries, COMPX 17B, VGN F1, AULA F75, RealTek/MCHOSE, Finalmouse, etc.), native Win32 BLE GATT (`0x180F`/`0x2A19`), Windows Bluetooth system properties (`DEVPKEY_Bluetooth_Battery`), and XInput official 4-level bands.
  - Never fabricates percentages or charging flags from unverified bytes; unknown devices display `—`.
- **Privacy & Security**: 100% local, zero telemetry, zero ads, runs as standard user (`asInvoker`).

### Build from Source

```powershell
cargo test
cargo build --release
```

---

## Code Signing Policy

Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

Please see our full [Code signing policy](CODE_SIGNING_POLICY.md) for details on build provenance, team roles, and privacy commitments.

## License

Licensed under the [MIT License](LICENSE). Inspired by and refactored from the open-source MIT project [MouseDock](https://github.com/late-autumn-gif/mousedock).
