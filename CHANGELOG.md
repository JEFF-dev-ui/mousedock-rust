# Changelog

## v2.0.0-alpha.8 (2026-12-19)

### Bug Fixes

- **Fix Settings Resetting After Updates & Antivirus `AppData\Roaming` Blocking** (`settings.rs`, `cache.rs`):
  - Fixed `AppSettings::from_json_str` silently falling back to defaults when legacy C# `settings.json` contained explicit JSON `null` fields (such as `"LowBatteryColor": null`, `"ChargingColor": null`); all top-level `null` entries are now stripped before deserialization.
  - Added resilient multi-tier persistence for settings (`%APPDATA%` -> `%LOCALAPPDATA%` / app-dir fallback + `HKCU\Software\MouseDock\SettingsJson` registry mirror stamped with `SavedAtUnix`) so settings always survive updates even when security software (e.g. 360 Active Defense) blocks new binaries from writing to `AppData\Roaming` (`os error 5`). Added `%LOCALAPPDATA%` fallback for `BatteryCache` as well.

## v2.0.0-alpha.7 (2026-12-19)

### Bug Fixes

- **Fix Taskbar Capsule Staying Visible Over Fullscreen Videos & Games** (`taskbar.rs`, `ui.rs`):
  - Fixed taskbar-mode capsules remaining visible on top of fullscreen videos (browser/UWP/F11) and borderless fullscreen games because fullscreen auto-hide previously skipped `SurfaceMode::Taskbar` and only lowered Z-order without calling `SW_HIDE`.
  - Added per-monitor `is_taskbar_covered_by_fullscreen` comparing the active foreground window against the monitor's full `rcMonitor` bounds (never mis-triggering on regular maximized windows confined to `rcWork`) combined with `SHQueryUserNotificationState`.
  - Wired instant `SW_HIDE` / `SW_SHOWNOACTIVATE` transitions into `WinEventHook` plus 1s lightweight polling for same-window web-fullscreen toggles, with independent per-screen handling for multi-monitor setups.

## v2.0.0-alpha.6 (2026-12-19)

### Highlights

- **Flyout Refresh Spin Animation & Zero-Overhead Vector Hover Tooltips** (`flyout.rs`, `flyout_win.rs`):
  - Reworked the refresh glyph with tangent-aligned arrowhead geometry and a smooth 0.62s Cubic Ease-Out 360° spin animation on click (timer stops automatically once settled for 0% idle CPU).
  - Added crisp high-contrast hover tooltip pills directly inside the Flyout D2D canvas for header icon buttons (`刷新电量` / `正在刷新…` / `打开设置` / `更多选项`) and the 4 theme swatches, with zero extra Win32 windows or RAM overhead.

## v2.0.0-alpha.5 (2026-12-19)

### Highlights

- **Idle D2D/DWrite Context Release, Adaptive Polling & Auto-Hide Taskbar Awareness**:
  - Lazily recreates the software D2D/DWrite renderer and releases it on 12s idle before trimming working set, slashing live idle footprint to **4.62 MB WorkingSet / 5.97 MB Private** with **0.00 ms (0%) idle CPU**.
  - Taskbar guard timer backs off to 4s when settled (relying on `SetWinEventHook` for instant Z-order recovery) and UIA layout cache extends to 10s; automatically hides capsules when Windows auto-hide taskbar slides out.
- **In-App One-Click Auto-Update with SHA-256 Verification**:
  - Added zero-dependency pure-Rust FIPS 180-4 SHA-256 verification against release `SHA256SUMS.txt` plus windowless self-replace & relaunch via WinHTTP, and non-intrusive silent startup update check (`AutoUpdate`).
- **Flyout Inline DPI & WASAPI Audio/Mic Quick Controls**:
  - Embedded 1-click mouse DPI presets (`800 / 1600 / 2400 / 3200`) and live Win32 WASAPI volume (`- / Mute / +`) + microphone mute controls directly into the left-click Flyout panel (zero extra idle RAM).
- **Fullscreen Auto-Hide & Floating Click-Through**:
  - Uses `SHQueryUserNotificationState` to temporarily hide Dock/Mini/Edge overlays during fullscreen games/video, and wires `WS_EX_TRANSPARENT` click-through toggle into the context menu.
- **Dual-Mode Connection Deduplication**:
  - Collapses duplicate entries when the same peripheral is connected over multiple transports simultaneously (e.g. USB wired charging + 2.4G dongle, or 2.4G + Bluetooth), preferring fresh/charging/wired state while preserving same-transport physical siblings.
- **Multi-Monitor Taskbar Support (`Shell_SecondaryTrayWnd`)**:
  - Added `TaskbarMonitorMode` (`Primary`, `All`, `Secondary` with safe single-monitor fallback) syncing capsules across secondary taskbars with per-monitor Flyout placement.
- **Custom Text/Alert Colors & TWS Per-Bud Battery Model**:
  - Added customizable `TaskbarTextColor`, `LowBatteryColor`, and `ChargingColor` (`#RRGGBB` + quick presets menu), plus `TwsBattery` (Left / Right / Case) model and UI formatting.
- Verified **48/48** unit tests passing (`cargo test --offline`, 0 warnings) and **987 KB (0.96 MB)** locked single-file binary.

## v2.0.0-alpha.4 (2026-12-19)

### Highlights

- **Filter Non-Battery Magnetic Charging Docks** (`routes.rs`, `hid_enum.rs`): Added `is_non_battery_dock` to skip non-battery power docks such as `MCHOSE MagDock` (`3837:1012`) before HID querying. Live `--detect` verified MagDock is gone while `MCHOSE A7 V2 Ultra+` (`85%`) and `MCHOSE K87 V3` (`94%`) continue reading cleanly.
- **Protocol Reader Hit Cache** (`cache.rs`, `readers.rs`, `hid_enum.rs`, `lib.rs`): Persists the last successful protocol reader per physical device instance in `BatteryCache` (backward-compatible with existing cache JSON) to fast-path startup and resume polling, with automatic fallback to full vendor dispatch on failure.
- **System-Adaptive Tray Icon Contrast** (`tray_icon.rs`, `ui.rs`): Tray battery icons now adapt automatically to Windows light/dark taskbar themes (`SystemUsesLightTheme`) with high-contrast text, border, and state colors, and refresh live on `WM_SETTINGCHANGE`.
- **Compact Taskbar Icon-Text Spacing** (`settings.rs`, `surfaces.rs`, `ui.rs`): Added `TaskbarItemGap` (`-6` / `-4` / `-2` / `0` / `+2`) under the context menu to tighten or relax icon-to-text spacing in the taskbar capsule while keeping hit-testing and sliding hover highlights aligned.
- **Admin-Free Scheduled Task Autostart & Idle Working-Set Trimming** (`autostart.rs`, `ui.rs`): Autostart now prefers a current-user `LogonTrigger` scheduled task (`schtasks /SC ONLOGON /RL LIMITED`, windowless, cleans up legacy `HKCU\Run` to avoid duplicates, falls back to `HKCU\Run` if restricted). Added one-shot idle `SetProcessWorkingSetSize` trimming 12s after scans/window close, reducing live `WorkingSet` from **30.48 MB down to 6.06 MB** (~80% drop) at ~0% idle CPU.
- Verified **44/44** unit tests passing (`cargo test --offline`, 0 warnings), **948.5 KB (0.93 MB)** locked release executable.

## v2.0.0-alpha.3 (2026-12-19)

### Highlights

- **400+ Wireless Peripheral Coverage & Full Utility Extensions**:
  - Consolidates all Phase 3 & Phase 4 milestones into a public preview release: 70+ protocol families plus data-driven 180+ peripheral catalog (mice, keyboards, headsets, controllers), mouse DPI read/quick-switch, pure Win32 WASAPI audio & microphone mute controls, custom device renaming, sanitized `--probe` diagnostics export, and pure WinHTTP `--check-update`.
  - Added optional local self-signing helper `scripts/sign-local.ps1` for personal builds and refreshed bilingual `README.md` with benchmark comparison table and full CLI guide.
  - Verified **43/43** unit tests passing, **894 KB (0.87 MB)** single-file executable, **~8.2 MB** private RAM, **0% idle CPU**.

## v2.0.0-alpha.2 (2026-12-18)

### Highlights

- **Phase 3B + Phase 4 Full Peripheral Catalog (180+ Additional Devices) & Core Utility Extensions**:
  - **Data-Driven 180+ Peripheral Catalog** (`additional.rs`): Added Glorious Model O/D/O 2/D 2 PRO, full VAXEE/ZYGEN 11-model lineup, Endgame Gear OP1w/XM2w 4K (with paired model verification), Darmoshark M3 PRO/N5, Orbital Pathfinder V1, Cooler Master MM712/MM731, Xiaomi Gaming Mouse 2, HyperX Pulsefire Haste/Dart, SteelSeries Aerox 3/5/9 & Prime, AUSDOM G02–G04/M05–M06, AJAZZ, VGN Dragonfly/F1/F2/Y2/UFO, ATK, NuPhy Air75/Halo75/WH80/Node 100 LP, WOBKEY Rainy75 V2, Epomaker, MonsGeek M1 V5 VIA, Meletrix Zoom64/75, Lofree Flow2/Hypace, CHERRY MX/XTRFY, Razer BlackWidow/DeathStalker/Joro keyboards, ROG Falchion/Azoth/Scope keyboards, Alienware Pro keyboard, Corsair K65 PLUS/VIRTUOSO/HS80, Logitech G533, SteelSeries Arctis 1/7/7P/7X/9 Legacy, HyperX Cloud Flight/S, AULA G7/F87/NOVA98, and XIBERIA headsets.
  - **Additional Headset Receivers & Controllers**: Added Logitech Centurion (G PRO X 2 / G522 / ASTRO A20 X), G325 LIGHTSPEED, ASTRO A50 Gen 3 & 4 base stations, ROG Strix Go 2.4, Razer Nari / Barracuda X 2021 / Kraken V4 / BlackShark V3 X, Fractal Scape, AULA A7 Pro, and Beitong Kunpeng 70 (`20BC:5130`).
  - **Mouse DPI Read & Quick Switch** (`dpi.rs`): Added Logitech HID++ `0x2201`, Razer Feature `0x85/0x05`, and COMPX 17B DPI read/write support via context menu (400–3200 DPI) and `--dpi` / `--dpi-set <N>` CLI.
  - **Pure Win32 WASAPI Audio Control** (`audio.rs`): Added zero-extra-crate Windows CoreAudio endpoint discovery, headset detection, volume ±10%, playback/microphone mute toggle in context menu and `--audio` / `--volume <N>` / `--mute-mic` CLI.
  - **Custom Device Rename, Diagnostics Export & Built-In WinHTTP Update Check**: Added native Win32 rename dialog in Settings (`DeviceNames` persistence), sanitized JSON diagnostic report export (`--probe` & Settings/menu), and zero-bloat WinHTTP GitHub Release update checker (`--check-update` & Settings/menu). Single-file binary remains **894 KB (0.87 MB)** with 43/43 tests passing.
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
