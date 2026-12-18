# Changelog

## v2.0.0-alpha.2 (2026-12-18)

### Highlights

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
