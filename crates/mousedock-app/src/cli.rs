use mousedock_core::SettingsStore;
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};

pub fn is_diagnostic_command(args: &[String]) -> bool {
    args.iter().any(|a| {
        matches!(
            a.as_str(),
            "--detect"
                | "--battery"
                | "--json"
                | "--dpi"
                | "--dpi-set"
                | "--audio"
                | "--volume"
                | "--mute-mic"
                | "--probe"
                | "--check-update"
                | "--help"
                | "-h"
                | "--version"
                | "-v"
        )
    })
}

pub fn run(args: &[String]) {
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }

    if args.iter().any(|a| a == "--version" || a == "-v") {
        println!("MouseDock {} (Rust Native)", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("MouseDock {} - 轻量原生外设电量监控", env!("CARGO_PKG_VERSION"));
        println!("用法:");
        println!("  MouseDock.exe                启动桌面常驻面板与系统托盘");
        println!("  MouseDock.exe --tray         静默启动到系统托盘");
        println!("  MouseDock.exe --detect       扫描所有无线外设并打印诊断信息");
        println!("  MouseDock.exe --battery      扫描并打印简洁电量摘要");
        println!("  MouseDock.exe --json         以 JSON 输出当前扫描结果");
        println!("  MouseDock.exe --dpi          读取在线鼠标的当前 DPI 与档位");
        println!("  MouseDock.exe --dpi-set N    设置在线鼠标目标 DPI（100-35000）");
        println!("  MouseDock.exe --audio        列出活跃音频播放/麦克风端点与音量");
        println!("  MouseDock.exe --volume N     设置默认播放设备音量（0-100）");
        println!("  MouseDock.exe --mute-mic     切换默认麦克风静音状态");
        println!("  MouseDock.exe --probe        输出脱敏 HID/蓝牙诊断报告 JSON");
        println!("  MouseDock.exe --check-update 检查 GitHub 最新版本");
        return;
    }

    // --dpi-set <N>
    if let Some(pos) = args.iter().position(|a| a == "--dpi-set") {
        let Some(val) = args.get(pos + 1).and_then(|s| s.parse::<u16>().ok()) else {
            println!("用法: MouseDock.exe --dpi-set <100..35000>");
            return;
        };
        match mousedock_hal::dpi::set_mouse_dpi(None, None, val) {
            Ok((name, actual)) => println!("{name}: DPI 已设为 {actual}"),
            Err(err) => println!("设置 DPI 失败: {err}"),
        }
        return;
    }

    // --dpi
    if args.iter().any(|a| a == "--dpi") {
        let list = mousedock_hal::dpi::scan_dpi_devices();
        if list.is_empty() {
            println!("未发现支持实时 DPI 读取的在线鼠标。");
        } else {
            for d in list {
                println!(
                    "{} ({:04X}:{:04X}) | 当前 DPI: {} | 范围: {}-{} (步进 {}) | 档位: {:?} | {}",
                    d.device_name,
                    d.vid,
                    d.pid,
                    d.current_dpi,
                    d.min_dpi,
                    d.max_dpi,
                    d.step,
                    d.stages,
                    d.protocol
                );
            }
        }
        return;
    }

    // --volume <0..100>
    if let Some(pos) = args.iter().position(|a| a == "--volume") {
        let Some(val) = args.get(pos + 1).and_then(|s| s.parse::<u8>().ok()) else {
            println!("用法: MouseDock.exe --volume <0..100>");
            return;
        };
        match mousedock_hal::audio::set_endpoint_volume(None, val) {
            Ok((name, actual)) => println!("{name}: 音量已设为 {actual}%"),
            Err(err) => println!("设置音量失败: {err}"),
        }
        return;
    }

    // --mute-mic
    if args.iter().any(|a| a == "--mute-mic") {
        match mousedock_hal::audio::toggle_endpoint_mute(None, true) {
            Ok((name, muted)) => {
                println!("{name}: 麦克风已{}", if muted { "静音" } else { "取消静音" })
            }
            Err(err) => println!("切换麦克风静音失败: {err}"),
        }
        return;
    }

    // --audio
    if args.iter().any(|a| a == "--audio") {
        let list = mousedock_hal::audio::enumerate_audio_endpoints();
        if list.is_empty() {
            println!("未发现活跃的 Windows 音频端点。");
        } else {
            for ep in list {
                let kind = if ep.is_capture {
                    "麦克风"
                } else if ep.is_headset {
                    "耳机"
                } else {
                    "播放"
                };
                let def = if ep.is_default { " [默认]" } else { "" };
                let vol = ep
                    .volume
                    .map(|v| format!("{v}%"))
                    .unwrap_or_else(|| "-".into());
                let mute = match ep.muted {
                    Some(true) => " [已静音]",
                    Some(false) => "",
                    None => "",
                };
                println!("[{kind}]{def} {} | 音量: {vol}{mute}", ep.name);
            }
        }
        return;
    }

    // --check-update
    if args.iter().any(|a| a == "--check-update") {
        match mousedock_hal::updater::check_latest_release(env!("CARGO_PKG_VERSION")) {
            Ok(res) => {
                if res.has_update {
                    println!(
                        "发现新版本: {}（当前 {}）\n发布页: {}",
                        res.latest_tag, res.current_version, res.release_url
                    );
                } else {
                    println!("当前已是最新版本（{} / 远端 {}）。", res.current_version, res.latest_tag);
                }
            }
            Err(err) => println!("检查更新失败: {err}"),
        }
        return;
    }

    let store = SettingsStore::detect();
    let (settings, _) = store.load();

    // --probe
    if args.iter().any(|a| a == "--probe") {
        println!("{}", mousedock_hal::probe::build_diagnostic_report_json(&settings));
        return;
    }

    let devices = mousedock_hal::scan_all_devices(&settings);

    if args.iter().any(|a| a == "--json") {
        if let Ok(text) = serde_json::to_string_pretty(&devices) {
            println!("{text}");
        }
        return;
    }

    if devices.is_empty() {
        println!("未发现受支持的无线外设。");
        return;
    }

    let detect_verbose = args.iter().any(|a| a == "--detect");
    for d in &devices {
        let chg = if d.charging { " [充电中]" } else { "" };
        if detect_verbose {
            println!(
                "{} | {} | {} | {:04X}:{:04X} | {} {} | reader={} | id={} | {}",
                d.display_name(),
                d.kind.label_zh(),
                d.transport,
                d.vid,
                d.pid,
                d.level_text(),
                chg,
                d.handled_by,
                d.id,
                d.diagnostic
            );
        } else {
            println!(
                "{} ({}, {}): {}{}",
                d.display_name(),
                d.kind.label_zh(),
                d.transport,
                d.level_text(),
                chg
            );
        }
    }
}
