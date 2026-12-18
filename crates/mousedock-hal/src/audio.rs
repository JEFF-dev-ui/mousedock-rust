use windows::core::GUID;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;

/// `PKEY_Device_FriendlyName` = `{A45C254E-DF1C-4EFD-8020-67D146A850E0}, 14`
const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0),
    pid: 14,
};

/// `PKEY_AudioEndpoint_FormFactor` = `{1DA5D803-D492-4EDD-8C23-E0C0FFEE7F0E}, 0`
const PKEY_AUDIO_ENDPOINT_FORM_FACTOR: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x1DA5D803_D492_4EDD_8C23_E0C0FFEE7F0E),
    pid: 0,
};

#[derive(Debug, Clone)]
pub struct AudioEndpoint {
    pub id: String,
    pub name: String,
    pub is_capture: bool,
    pub is_headset: bool,
    pub is_default: bool,
    pub volume: Option<u8>,
    pub muted: Option<bool>,
}

struct ComGuard(bool);
impl ComGuard {
    fn init() -> Self {
        let ok = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
        Self(ok)
    }
}
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn is_headset_name_or_form(name: &str, form_factor: i32) -> bool {
    if form_factor == 3 || form_factor == 5 {
        return true;
    }
    let low = name.to_ascii_lowercase();
    low.contains("headphone")
        || low.contains("headset")
        || low.contains("earphone")
        || low.contains("earbud")
        || low.contains("hyperx")
        || low.contains("arctis")
        || low.contains("blackshark")
        || low.contains("barracuda")
        || low.contains("mchose v9")
        || low.contains("airpods")
        || name.contains("耳机")
        || name.contains("耳麦")
}

unsafe fn read_device_info(
    dev: &IMMDevice,
    is_capture: bool,
    default_id: Option<&str>,
) -> Option<AudioEndpoint> {
    let raw_id = dev.GetId().ok()?;
    let id = raw_id.to_string().unwrap_or_default();
    CoTaskMemFree(Some(raw_id.0 as *const _));
    if id.is_empty() {
        return None;
    }

    let mut name = String::from("音频设备");
    let mut form_factor = -1i32;
    if let Ok(store) = dev.OpenPropertyStore(STGM_READ) {
        if let Ok(mut pv) = store.GetValue(&PKEY_DEVICE_FRIENDLY_NAME) {
            let s = pv.to_string();
            if !s.is_empty() {
                name = s;
            }
            let _ = PropVariantClear(&mut pv);
        }
        if let Ok(mut pv) = store.GetValue(&PKEY_AUDIO_ENDPOINT_FORM_FACTOR) {
            if let Ok(v) = u32::try_from(&pv) {
                form_factor = v as i32;
            }
            let _ = PropVariantClear(&mut pv);
        }
    }

    let mut volume = None;
    let mut muted = None;
    if let Ok(vol) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
        if !is_capture {
            if let Ok(scalar) = vol.GetMasterVolumeLevelScalar() {
                if scalar.is_finite() && (0.0..=1.0).contains(&scalar) {
                    volume = Some((scalar * 100.0).round().clamp(0.0, 100.0) as u8);
                }
            }
        }
        if let Ok(m) = vol.GetMute() {
            muted = Some(m.as_bool());
        }
    }

    let is_default = default_id
        .map(|d| d.eq_ignore_ascii_case(&id))
        .unwrap_or(false);
    let is_headset = !is_capture && is_headset_name_or_form(&name, form_factor);

    Some(AudioEndpoint {
        id,
        name,
        is_capture,
        is_headset,
        is_default,
        volume,
        muted,
    })
}

/// 枚举当前所有活跃的 Windows 音频播放与麦克风端点（纯 Win32 WASAPI）。
pub fn enumerate_audio_endpoints() -> Vec<AudioEndpoint> {
    let _com = ComGuard::init();
    let mut out = Vec::new();
    unsafe {
        let Ok(enumerator): windows::core::Result<IMMDeviceEnumerator> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return out;
        };

        for (flow, is_capture) in [(eRender, false), (eCapture, true)] {
            let default_id = enumerator
                .GetDefaultAudioEndpoint(flow, eConsole)
                .ok()
                .and_then(|d| {
                    let raw = d.GetId().ok()?;
                    let s = raw.to_string().ok();
                    CoTaskMemFree(Some(raw.0 as *const _));
                    s
                });

            let Ok(col) = enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else {
                continue;
            };
            let count = col.GetCount().unwrap_or(0);
            for i in 0..count {
                if let Ok(dev) = col.Item(i) {
                    if let Some(info) = read_device_info(&dev, is_capture, default_id.as_deref()) {
                        out.push(info);
                    }
                }
            }
        }
    }
    out
}

/// 设置默认播放设备（或指定 ID）的主音量（0–100%）。
pub fn set_endpoint_volume(endpoint_id: Option<&str>, percent: u8) -> Result<(String, u8), String> {
    let pct = percent.min(100);
    let _com = ComGuard::init();
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("WASAPI 初始化失败: {e}"))?;
        let dev = if let Some(id) = endpoint_id {
            let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
            enumerator
                .GetDevice(windows::core::PCWSTR(wide.as_ptr()))
                .map_err(|_| "所选音频设备已断开".to_string())?
        } else {
            enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|_| "未找到默认播放设备".to_string())?
        };
        let vol: IAudioEndpointVolume = dev
            .Activate(CLSCTX_ALL, None)
            .map_err(|_| "该设备不支持音量控制".to_string())?;
        vol.SetMasterVolumeLevelScalar(pct as f32 / 100.0, std::ptr::null())
            .map_err(|_| "写入音量失败".to_string())?;
        let actual = vol
            .GetMasterVolumeLevelScalar()
            .ok()
            .map(|s| (s * 100.0).round().clamp(0.0, 100.0) as u8)
            .unwrap_or(pct);
        let name = read_device_info(&dev, false, None)
            .map(|i| i.name)
            .unwrap_or_else(|| "默认音频设备".into());
        Ok((name, actual))
    }
}

/// 切换指定端点（或默认麦克风/播放设备）的静音状态，返回新静音状态。
pub fn toggle_endpoint_mute(
    endpoint_id: Option<&str>,
    capture: bool,
) -> Result<(String, bool), String> {
    let _com = ComGuard::init();
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("WASAPI 初始化失败: {e}"))?;
        let dev = if let Some(id) = endpoint_id {
            let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
            enumerator
                .GetDevice(windows::core::PCWSTR(wide.as_ptr()))
                .map_err(|_| "所选音频设备已断开".to_string())?
        } else {
            enumerator
                .GetDefaultAudioEndpoint(if capture { eCapture } else { eRender }, eConsole)
                .map_err(|_| {
                    if capture {
                        "未找到默认麦克风设备".to_string()
                    } else {
                        "未找到默认播放设备".to_string()
                    }
                })?
        };
        let vol: IAudioEndpointVolume = dev
            .Activate(CLSCTX_ALL, None)
            .map_err(|_| "该设备不支持静音控制".to_string())?;
        let cur = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
        let next = !cur;
        vol.SetMute(next, std::ptr::null())
            .map_err(|_| "切换静音失败".to_string())?;
        let name = read_device_info(&dev, capture, None)
            .map(|i| i.name)
            .unwrap_or_else(|| "音频设备".into());
        Ok((name, next))
    }
}
