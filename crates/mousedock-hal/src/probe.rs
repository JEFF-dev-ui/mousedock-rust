use mousedock_core::AppSettings;
use serde_json::json;

use crate::audio::enumerate_audio_endpoints;
use crate::dpi::scan_dpi_devices;
use crate::hid_enum::enumerate_hid_collections;
use crate::scan_all_devices;

/// 生成脱敏后的本机外设与 HID 集合诊断报告 JSON（类似 Octans Diagnostics，便于快速适配未知设备）。
pub fn build_diagnostic_report_json(settings: &AppSettings) -> String {
    let devices = scan_all_devices(settings);
    let cols = enumerate_hid_collections();
    let dpis = scan_dpi_devices();
    let audio = enumerate_audio_endpoints();

    let col_rows: Vec<serde_json::Value> = cols
        .iter()
        .map(|c| {
            json!({
                "vid": format!("{:04X}", c.vid),
                "pid": format!("{:04X}", c.pid),
                "product": c.product,
                "usage_page": format!("0x{:04X}", c.caps.usage_page),
                "usage": format!("0x{:04X}", c.caps.usage),
                "input_len": c.caps.input_len,
                "output_len": c.caps.output_len,
                "feature_len": c.caps.feature_len,
            })
        })
        .collect();

    let dpi_rows: Vec<serde_json::Value> = dpis
        .iter()
        .map(|d| {
            json!({
                "device": d.device_name,
                "vid": format!("{:04X}", d.vid),
                "pid": format!("{:04X}", d.pid),
                "protocol": d.protocol,
                "current_dpi": d.current_dpi,
                "stages": d.stages,
            })
        })
        .collect();

    let audio_rows: Vec<serde_json::Value> = audio
        .iter()
        .map(|a| {
            json!({
                "name": a.name,
                "capture": a.is_capture,
                "headset": a.is_headset,
                "default": a.is_default,
                "volume": a.volume,
                "muted": a.muted,
            })
        })
        .collect();

    let report = json!({
        "app": "MouseDock Rust Native",
        "version": env!("CARGO_PKG_VERSION"),
        "safe_mode": settings.safe_mode,
        "devices": devices,
        "dpi_devices": dpi_rows,
        "audio_endpoints": audio_rows,
        "hid_collections": col_rows,
    });
    serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".into())
}
