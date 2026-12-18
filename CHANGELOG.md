# Changelog

## v2.0.0-alpha.2 (2026-12-18)

### Highlights

- **Phase 3 Wide Peripheral Protocol Expansion (70+ Protocol Families, 250+ VID:PIDs)**:
  - **Mice** (`inphic.rs`, `mouse_expansion.rs`, `rapoo.rs`, `gpw.rs`): Added MCHOSE A7 V2 Pro / Ultra+ (`11/F9` XOR `0xFF`, live-verified 85%), A7 V3 MHUB v2 (`0x4D`), L7 Pro, A5 V2; Inphic full lineup (Split Receiver `1D57:FA60/FA65`, Legacy `0x10`, `0x40/0x41` status with AJ159/DELUX collision guards); Rapoo passive Input `0x07`/`0xBB` (VT3/VT3S/VT3 PRO V2/VT9 PRO); original Logitech GPW `0x1001` voltage curve (502-point discharge + 41-point charge, rejects CV plateau); plus 35+ families including WLmouse, Lamzu, G-Wolves, Scyrox, Pulsar, VGN/VXE, Ninjutso Sora V2/V3, Waizowl, Hitscan, Akko, Delux, AULA V9, Hecate, Keychron, NZXT, ROG 8K, Corsair Bragi, AJAZZ AJ159 PRO, Royuan, Incott, X7, X23 Pro, Zynoo, Hechi, Ausdom, SC525, and IPI.
  - **Keyboards** (`mchose_kb.rs`, `keyboard_expansion.rs`): Added MCHOSE K87 V3 (QHW `0x4D`, live-verified 94%), G98 V3, G87/G75 V2/K99 (`MchoseBy`), K99 V3 (`Glw`); ATK HFD; AJAZZ AK980/AK820 MAX (`SonixRf32`/`Nova`); CHERRY; Lofree; VGN V98Pro V1–V4 / N75 Pro / VXE75 / S99 / ATK V75X; ROG Direct; IROK / Neon75 Turbo / Valkyrie VK99 / Keycool K19 (`Royuan`/`Relay`); Langtu; PMO WAVE 75 / Aurora 80 / P75.
  - **Headsets** (`headsets.rs`, `headset_expansion.rs`): Added HyperX Cloud II / II Core / III / Alpha / Alpha 2 / Stinger 2 / Flight 2; Corsair VOID / HS70 (with mic-boom bit mask & offline handling); SteelSeries Arctis / Nova 24-PID lineup (Arctis 7+, Nova 3P/5/7/7 Gen 2, Nova Pro Base & Omni, Nova Elite, GameBuds); Razer BlackShark V2 Pro / Barracuda PA / BlackShark V3; ROG headsets; ATK N9 V2 / MCHOSE V9 Pro / Bolutek / MHUB headsets.
  - **Controllers** (`controllers.rs`): Added Sony DualSense / Edge / DualShock 4 (with `0xA1` IEEE CRC-32 for Bluetooth), Nintendo Switch Pro / Joy-Con (4-band truthful reporting), 8BitDo, Flydigi Vader 5 / Apex 5 (5-band truthful reporting), and LeadJoy (JSON + checksum).
  - Single-file binary remains **768 KB (0.75 MB)** with 40/40 unit tests passing and zero compiler warnings.
- **RK R98Pro V2 2.4G Keyboard Protocol, Complete 5-Position Taskbar Anchors & Adjustable Background Opacity**:
  - Added read-only RK R98Pro V2 (`258A:01BB` / `258A:0233`) connection, identity (`0A0000000046`), and battery/charging protocol (`mousedock-protocol/src/rk.rs`).
  - Completed all 5 taskbar positioning modes (`Left`, `IconsLeft`, `IconsRight`, `Tray`, and free click-and-drag `Custom`), combining background UI Automation with a pure Win32 `Start + ReBarWindow32` geometry fallback so icons are never overlapped even if security software blocks cross-process UIA.
  - Added adjustable taskbar capsule background opacity (`0%`, `25%`, `50%`, `75%`, `100%`) across Flyout, Settings, and context menu while maintaining click-through protection at `0%`.
- **In-Icon Liquid-Fill Battery Glyphs & Free Taskbar Drag Positioning**:
  - Replaced external battery bars in the taskbar capsule and Flyout panel with minimalist bottom-up liquid-fill vector glyphs (`draw_filled_battery_glyph`) across Mouse, Keyboard, Headset, Controller, and generic peripherals.
  - Added flexible taskbar anchor modes (`TaskbarAnchor::Left` default / `Tray` / `Custom`) plus direct click-and-drag horizontal repositioning right on the taskbar (with 6px drag threshold to separate dragging from Flyout click, automatic taskbar clamping, and quick anchor switches in Flyout, Settings, and context menu).
- **Filter Disconnected Paired Bluetooth Devices**:
  - Added pure Win32 `DEVPKEY_Aep_IsConnected` (`{83DA6326-97A6-4088-9453-A1923F573B29}, 15`) parent-walking check across `bt_system`, `ble`, and Bluetooth `hid_enum` paths so paired-but-disconnected Bluetooth peripherals with cached battery values no longer appear in the device list or taskbar.
- **Custom Modern App Icon, DWM Theme-Matched Titlebar & Legacy Settings Fix**:
  - Designed a modern minimalist app icon (midnight-indigo to mint-cyan rounded gradient with a 3-segment energy ring and glowing star core, `assets/app.ico` with 16/24/32/48/256px) and upgraded zero-dep `build.rs` to embed `RT_ICON`, `RT_GROUP_ICON`, and `RT_MANIFEST` in one COFF `.rsrc` object.
  - Applied Win11 native `DwmSetWindowAttribute` (`DWMWA_USE_IMMERSIVE_DARK_MODE`, `DWMWA_CAPTION_COLOR`, `DWMWA_TEXT_COLOR`, `DWMWA_BORDER_COLOR`) to the Settings window so the top titlebar seamlessly blends with every theme.
  - Fixed a bug where legacy C# `settings.json` (`SelectedDeviceIds` with `ble-*`/`instance-*`) hid all detected Rust devices on the taskbar (`—`), adding both v9 migration cleanup and HAL fallback protection, plus direct-write fallback when `.tmp` creation is blocked.
- **Smooth Taskbar Micro-Animations & Slide-Up Vector Flyout**:
  - Added on-demand 60fps damped animations for the taskbar capsule (timer automatically stops once settled for 0% idle CPU): smooth hover fade, sliding per-device slot highlight pill, left-click press bounce, appear fade-in, and charging shimmer/pulse.
  - Replaced left-click plain menu with an on-demand native Direct2D **Flyout Panel** featuring a 210ms cubic ease-out slide-up fade-in (`14px -> 0px`) and 140ms quadratic ease-in slide-down fade-out (window destroyed on close for zero idle RAM). Includes interactive device cards, 1-click taskbar style toggles, 4 theme swatches, refresh, settings, and quick mode switching; right-click still opens the full Win32 context menu.
- **Modern Taskbar Capsule & Zero Click-Through**:
  - Added unified rounded taskbar capsule (`capsule` default) adaptive to Windows 11 light/dark taskbar, featuring compact device glyphs, bold percentages, rounded battery meter bars, dividers, hover highlight, and `IDC_HAND` cursor.
  - Added continuous non-zero alpha hit-guard across all 3 taskbar styles (`capsule`, `ring`, `card`) with `MA_NOACTIVATE` handling so clicks never fall through to `Shell_TrayWnd`.
  - Added left-click & right-click quick menu anchored 4px above the capsule left edge with live peripheral status summary at the top and 220ms reopen debounce.
- **Taskbar Stability & Z-Order Protection**:
  - Split hidden host controller window and on-demand surface window, combined with `SetWinEventHook` (`EVENT_SYSTEM_FOREGROUND`, `EVENT_SYSTEM_CAPTUREEND`, `EVENT_OBJECT_REORDER`) to keep the taskbar capsule above `Shell_TrayWnd` on click while automatically yielding to fullscreen applications.
- **Protocols & Native Settings UI**:
  - Added native Win32 `SetupAPI` + `CfgMgr32` system Bluetooth battery (`DEVPKEY_Bluetooth_Battery`), `xinput1_4.dll` 4-level controller bands, `BatteryCache` stale fallback, and 6 high-frequency 2.4G HID protocols (COMPX 17B, VGN F1, AULA F75, RealTek/MCHOSE, Finalmouse, VGN Neon75).
  - Added on-demand vector native Settings window, multi-device tray icons (up to 4), low/full battery notifications, Dock header quick buttons, and taskbar scroll zoom (50%–150%).
- **CI/CD & Code Signing Policy**:
  - Added transparent GitHub Actions CI & Release workflows, MIT `LICENSE`, and `CODE_SIGNING_POLICY.md` for SignPath Foundation compliance.

## v2.0.0-alpha.1 (2026-12-17)

- Initial pure Rust + Win32 + Direct2D software rendering workspace (`mousedock-core`, `mousedock-protocol`, `mousedock-hal`, `mousedock-render`, `mousedock-app`), zero-dependency COFF `RT_MANIFEST` (`asInvoker`, `PerMonitorV2`), native Win32 BLE GATT reader, 4 vector themes, and foundational HID protocols.
