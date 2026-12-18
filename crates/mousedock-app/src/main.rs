#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod flyout_win;
mod settings_win;
mod single_instance;
mod ui;

fn install_crash_log(store: &mousedock_core::SettingsStore) {
    let dir = store.dir().to_path_buf();
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::create_dir_all(&dir);
        let msg = format!("MouseDock Rust panic: {info}\n");
        let _ = std::fs::write(dir.join("rust-crash.log"), msg);
    }));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // 诊断 CLI 模式：无需启动 GUI，也不受单实例互斥限制（与原版 App.xaml.cs 保持一致）
    if cli::is_diagnostic_command(&args) {
        cli::run(&args);
        return;
    }

    let store = mousedock_core::SettingsStore::detect();
    install_crash_log(&store);

    let quiet_startup = args.iter().any(|a| a == "--tray");

    let _guard = match single_instance::acquire(&store, quiet_startup) {
        Some(g) => g,
        None => return,
    };

    if let Err(err) = ui::run(store.clone()) {
        let _ = std::fs::create_dir_all(store.dir());
        let _ = std::fs::write(
            store.dir().join("rust-crash.log"),
            format!("MouseDock 启动失败: {err}\n"),
        );
    }
}
