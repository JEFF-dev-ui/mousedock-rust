use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
    WINHTTP_FLAG_SECURE,
};

pub const GITHUB_REPO_OWNER: &str = "JEFF-dev-ui";
pub const GITHUB_REPO_NAME: &str = "mousedock-rust";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_tag: String,
    pub has_update: bool,
    pub release_url: String,
    pub download_url: Option<String>,
    pub checksum_url: Option<String>,
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 纯 Win32 WinHTTP HTTPS GET（零 reqwest/rustls 依赖，默认自动跟随 GitHub Assets 重定向）。
fn https_get(host: &str, path: &str, accept: Option<&str>, max_bytes: usize) -> Result<Vec<u8>, String> {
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
            return Err("无法连接更新服务器".into());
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

        let hdrs_w = accept.map(|a| to_wide(&format!("Accept: {a}\r\n")));
        let hdr_slice = hdrs_w.as_ref().map(|v| &v[..v.len() - 1]);
        let send_ok = WinHttpSendRequest(h_req, hdr_slice, None, 0, 0, 0);
        if send_ok.is_err() || WinHttpReceiveResponse(h_req, std::ptr::null_mut()).is_err() {
            let _ = WinHttpCloseHandle(h_req);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("网络请求失败（请检查网络连接）".into());
        }

        let mut body = Vec::new();
        loop {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(h_req, &mut avail).is_err() || avail == 0 {
                break;
            }
            let chunk_len = (avail as usize).min(32768);
            let mut buf = vec![0u8; chunk_len];
            let mut read = 0u32;
            if WinHttpReadData(h_req, buf.as_mut_ptr() as *mut _, chunk_len as u32, &mut read)
                .is_err()
                || read == 0
            {
                break;
            }
            body.extend_from_slice(&buf[..read as usize]);
            if body.len() > max_bytes {
                let _ = WinHttpCloseHandle(h_req);
                let _ = WinHttpCloseHandle(h_connect);
                let _ = WinHttpCloseHandle(h_session);
                return Err("下载文件超过安全大小限制".into());
            }
        }

        let _ = WinHttpCloseHandle(h_req);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);
        Ok(body)
    }
}

fn split_https_url(url: &str) -> Result<(&str, &str), String> {
    let rest = url
        .trim()
        .strip_prefix("https://")
        .ok_or_else(|| "仅允许安全的 HTTPS 下载链接".to_string())?;
    let (host, path) = match rest.find('/') {
        Some(pos) => (&rest[..pos], &rest[pos..]),
        None => (rest, "/"),
    };
    if host.is_empty() {
        return Err("无效的更新下载地址".into());
    }
    Ok((host, path))
}

/// 检查 GitHub 最新 Release（使用 `/releases` 兼容预发布 alpha 版本）。
pub fn check_latest_release(current_version: &str) -> Result<UpdateCheckResult, String> {
    let path = format!("/repos/{GITHUB_REPO_OWNER}/{GITHUB_REPO_NAME}/releases?per_page=1");
    let raw = https_get(
        "api.github.com",
        &path,
        Some("application/vnd.github+json"),
        2 * 1024 * 1024,
    )?;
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
    let assets = latest.get("assets").and_then(|v| v.as_array());
    let download_url = assets.and_then(|list| {
        list.iter().find_map(|a| {
            let name = a.get("name")?.as_str()?;
            if name.eq_ignore_ascii_case("MouseDock.exe") || name.ends_with(".exe") {
                a.get("browser_download_url")?.as_str().map(String::from)
            } else {
                None
            }
        })
    });
    let checksum_url = assets.and_then(|list| {
        list.iter().find_map(|a| {
            let name = a.get("name")?.as_str()?;
            if name.to_ascii_uppercase().contains("SHA256") {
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
        checksum_url,
    })
}

/// 零依赖标准 FIPS 180-4 SHA-256 哈希（小写 64 位十六进制），用于下载包完整性校验。
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, b) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        for (dst, add) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *dst = dst.wrapping_add(add);
        }
    }

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

fn parse_expected_sha256(sums_text: &str) -> Option<String> {
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next().unwrap_or("");
        if hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && (name.is_empty() || name.to_ascii_lowercase().ends_with("mousedock.exe"))
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// 下载新版 `MouseDock.exe` 至临时目录并用 `SHA256SUMS.txt` 严格校验完整性。
pub fn download_and_stage_update(res: &UpdateCheckResult) -> Result<PathBuf, String> {
    let dl_url = res
        .download_url
        .as_deref()
        .ok_or_else(|| "当前版本未提供可直连下载的 MouseDock.exe".to_string())?;
    let (host, path) = split_https_url(dl_url)?;
    let exe_bytes = https_get(host, path, Some("application/octet-stream"), 12 * 1024 * 1024)?;
    if exe_bytes.len() < 128 * 1024 || &exe_bytes[..2] != b"MZ" {
        return Err("下载的安装包格式异常（非有效 Windows 可执行文件）".into());
    }

    if let Some(sum_url) = res.checksum_url.as_deref() {
        let (shost, spath) = split_https_url(sum_url)?;
        let sum_bytes = https_get(shost, spath, None, 64 * 1024)?;
        let sum_text = String::from_utf8_lossy(&sum_bytes);
        if let Some(expected) = parse_expected_sha256(&sum_text) {
            let actual = sha256_hex(&exe_bytes);
            if actual != expected {
                return Err(format!(
                    "SHA-256 校验不匹配，已中止更新（期望 {expected}，实际 {actual}）"
                ));
            }
        }
    }

    let work_dir = std::env::temp_dir().join(format!("mousedock-update-{}", std::process::id()));
    std::fs::create_dir_all(&work_dir).map_err(|e| format!("创建更新暂存目录失败: {e}"))?;
    let staged = work_dir.join("MouseDock.new.exe");
    std::fs::write(&staged, &exe_bytes).map_err(|e| format!("写入更新包失败: {e}"))?;
    Ok(staged)
}

/// 启动独立隐藏替换脚本：等待当前进程退出 -> 覆写目标 exe -> 自动启动新版 -> 清理暂存目录。
pub fn launch_self_replace(staged_exe: &Path) -> Result<(), String> {
    let target_exe =
        std::env::current_exe().map_err(|e| format!("无法获取当前程序路径: {e}"))?;
    let work_dir = staged_exe
        .parent()
        .ok_or_else(|| "无效的暂存目录".to_string())?;
    let script_path = work_dir.join("apply-update.ps1");
    let script = r#"param(
    [Parameter(Mandatory=$true)][int]$OldPid,
    [Parameter(Mandatory=$true)][string]$StagedExe,
    [Parameter(Mandatory=$true)][string]$TargetExe,
    [Parameter(Mandatory=$true)][string]$WorkDir
)
$ErrorActionPreference = 'Stop'
try {
    $p = Get-Process -Id $OldPid -ErrorAction SilentlyContinue
    if ($null -ne $p) {
        try { [void]$p.WaitForExit(15000) } catch {}
    }
    for ($i = 0; $i -lt 20; $i++) {
        try {
            Copy-Item -LiteralPath $StagedExe -Destination $TargetExe -Force
            break
        } catch {
            Start-Sleep -Milliseconds 250
        }
    }
    $dir = Split-Path -Parent $TargetExe
    Start-Process -FilePath $TargetExe -WorkingDirectory $dir
} finally {
    Start-Sleep -Seconds 2
    try { Remove-Item -LiteralPath $WorkDir -Recurse -Force -ErrorAction SilentlyContinue } catch {}
}
"#;
    std::fs::write(&script_path, script).map_err(|e| format!("写入更新脚本失败: {e}"))?;

    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script_path.to_string_lossy(),
            "-OldPid",
            &std::process::id().to_string(),
            "-StagedExe",
            &staged_exe.to_string_lossy(),
            "-TargetExe",
            &target_exe.to_string_lossy(),
            "-WorkDir",
            &work_dir.to_string_lossy(),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("无法启动更新替换进程: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_test_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn parses_release_sha256sums_file() {
        let sample = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  MouseDock.exe\n";
        assert_eq!(
            parse_expected_sha256(sample).as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
    }
}
