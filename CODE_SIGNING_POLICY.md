# Code Signing Policy

This document describes the **Code signing policy** for **MouseDock Rust** (`https://github.com/JEFF-dev-ui/mousedock-rust`).

## Project & License

- **Project Name**: MouseDock Rust (`MouseDock.exe`)
- **Source Repository**: https://github.com/JEFF-dev-ui/mousedock-rust
- **License**: [MIT License](LICENSE) (OSI-approved, no commercial dual-licensing, no proprietary or closed-source components)
- **Purpose**: Ultra-lightweight native Windows taskbar & tray battery monitor for wireless peripherals (mice, keyboards, headsets, and game controllers) built purely in Rust with Win32 and Direct2D software rendering.

## Free Code Signing Service

Free code signing on Windows is provided by [SignPath.io](https://signpath.io/), using a certificate issued by the [SignPath Foundation](https://signpath.org/).

## Build Provenance & Signing Process

1. All official release binaries (`MouseDock.exe`) are built exclusively from this public repository using transparent, automated **GitHub Actions** workflows (`.github/workflows/release.yml`), never on local developer machines.
2. Every release build runs the full automated Rust unit test suite (`cargo test`) prior to packaging.
3. Only tagged release artifacts produced directly by GitHub Actions from verified commits on `main` are eligible to be submitted for signing.
4. Release checksums (`SHA256SUMS.txt`) are published alongside each GitHub Release so users can verify binary integrity.

## Team Roles & Responsibilities

| Role | GitHub Account | Responsibilities |
| --- | --- | --- |
| Author / Maintainer / Committer | `@JEFF-dev-ui` | Source code development, pull request review, release tagging |
| Reviewer / Signing Approver | `@JEFF-dev-ui` | Verifies CI build provenance and approves signing requests |

Members must keep two-factor authentication (2FA) enabled on their GitHub accounts and SignPath accounts.

## Privacy & Security Policy

This program will **not** transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

- **No telemetry, analytics, ads, or bundled software**: MouseDock Rust operates completely locally.
- **No unverified hardware guessing**: Battery levels and charging flags are read strictly from verified HID, Bluetooth GATT, Windows Bluetooth device properties, or XInput APIs. Unknown readings are displayed as `—`.
- **Safe Mode**: Users can enable read-only Safe Mode at any time to suppress active vendor HID queries.
- **Least Privilege**: `MouseDock.exe` embeds an `asInvoker` Win32 application manifest and does not request Administrator elevation.
