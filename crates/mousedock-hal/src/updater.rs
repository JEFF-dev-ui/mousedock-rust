use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
    WINHTTP_FLAG_SECURE,
};

pub const GITHUB_REPO_OWNER: &str = "JEFF-dev-ui";
pub const GITHUB_REPO_NAME: &str = "mousedock-rust";

#[derive(Debug, Clone)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_tag: String,
    pub has_update: bool,
    pub release_url: String,
    pub download_url: Option<String>,
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 纯 Win32 WinHTTP HTTPS GET（零 reqwest/rustls 依赖，保持单文件 < 1 MB）。
fn https_get(host: &str, path: &str) -> Result<Vec<u8>, String> {
    unsafe {
        let ua = to_wide("MouseDock-Rust-Updater/2.0");
        let h_session = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return Err("WinHttpOpen 失败".into());
        }

        let host_w = to_wide(host);
        let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), 443, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return Err("无法连接 GitHub 服务器".into());
        }

        let verb_w = to_wide("GET");
        let path_w = to_wide(path);
        let h_req = WinHttpOpenRequest(
            h_connect,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if h_req.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("WinHttpOpenRequest 失败".into());
        }

        let hdrs = to_wide("Accept: application/vnd.github+json\r\n");
        let send_ok = WinHttpSendRequest(h_req, Some(&hdrs[..hdrs.len() - 1]), None, 0, 0, 0);
        if send_ok.is_err() || WinHttpReceiveResponse(h_req, std::ptr::null_mut()).is_err() {
            let _ = WinHttpCloseHandle(h_req);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("请求 GitHub Release 失败（请检查网络连接）".into());
        }

        let mut body = Vec::new();
        loop {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(h_req, &mut avail).is_err() || avail == 0 {
                break;
            }
            let chunk_len = (avail as usize).min(16384);
            let mut buf = vec![0u8; chunk_len];
            let mut read = 0u32;
            if WinHttpReadData(h_req, buf.as_mut_ptr() as *mut _, chunk_len as u32, &mut read)
                .is_err()
                || read == 0
            {
                break;
            }
            body.extend_from_slice(&buf[..read as usize]);
            if body.len() > 2 * 1024 * 1024 {
                break;
            }
        }

        let _ = WinHttpCloseHandle(h_req);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);
        Ok(body)
    }
}

/// 检查 GitHub 最新 Release（使用 `/releases` 兼容预发布 alpha 版本）。
pub fn check_latest_release(current_version: &str) -> Result<UpdateCheckResult, String> {
    let path = format!("/repos/{GITHUB_REPO_OWNER}/{GITHUB_REPO_NAME}/releases?per_page=1");
    let raw = https_get("api.github.com", &path)?;
    let arr: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|_| "解析 GitHub Release JSON 失败".to_string())?;
    let latest = arr
        .as_array()
        .and_then(|a| a.first())
        .ok_or_else(|| "仓库暂未发布任何 Release".to_string())?;

    let latest_tag = latest
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let release_url = latest
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/JEFF-dev-ui/mousedock-rust/releases")
        .to_string();
    let download_url = latest
        .get("assets")
        .and_then(|v| v.as_array())
        .and_then(|assets| {
            assets.iter().find_map(|a| {
                let name = a.get("name")?.as_str()?;
                if name.ends_with(".exe") {
                    a.get("browser_download_url")?.as_str().map(String::from)
                } else {
                    None
                }
            })
        });

    let norm_cur = current_version.trim().trim_start_matches('v');
    let norm_new = latest_tag.trim().trim_start_matches('v');
    let has_update = !norm_new.is_empty() && norm_new != norm_cur;

    Ok(UpdateCheckResult {
        current_version: current_version.to_string(),
        latest_tag,
        has_update,
        release_url,
        download_url,
    })
}
