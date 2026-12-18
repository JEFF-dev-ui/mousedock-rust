use mousedock_core::SettingsStore;
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};

pub fn is_diagnostic_command(args: &[String]) -> bool {
    args.iter().any(|a| {
        matches!(
            a.as_str(),
            "--detect" | "--battery" | "--json" | "--help" | "-h" | "--version" | "-v"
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
        println!("  MouseDock.exe              启动桌面常驻面板与系统托盘");
        println!("  MouseDock.exe --tray       静默启动到系统托盘");
        println!("  MouseDock.exe --detect     扫描所有无线外设并打印诊断信息");
        println!("  MouseDock.exe --battery    扫描并打印简洁电量摘要");
        println!("  MouseDock.exe --json       以 JSON 输出当前扫描结果");
        return;
    }

    let store = SettingsStore::detect();
    let (settings, _) = store.load();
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
