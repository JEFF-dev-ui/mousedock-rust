/// 主流鼠标 DPI 读写协议编解码（纯离线无 I/O）：
/// - Logitech HID++ `0x2201` Adjustable DPI（读档位范围、读实时 DPI、写目标 DPI）
/// - Razer 91B Feature DPI（`0x85` 读实时 X/Y DPI、`0x05` 写 X/Y DPI，带 XOR 校验）
/// - COMPX 17B DPI（读取激活档位与各档编码、切换激活档位，带 0x55 校验和）

pub const LOGI_FEATURE_ADJUSTABLE_DPI: u16 = 0x2201;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogiDpiRange {
    pub min_dpi: u16,
    pub max_dpi: u16,
    pub step: u16,
    pub discrete: Vec<u16>,
}

/// 解析 Logitech HID++ `0x2201` func 1 (`getSensorDpiList`) 响应（参数起始偏移 4）。
pub fn parse_logi_dpi_list(resp: &[u8]) -> Option<LogiDpiRange> {
    if resp.len() < 9 {
        return None;
    }
    // resp[4] = sensorIdx, resp[5..] = 大端 u16 列表，0x0000 终止；0xE000..=0xFFFF 表示步进值 (val - 0xE000)
    let mut min_dpi = u16::MAX;
    let mut max_dpi = 0u16;
    let mut step = 50u16;
    let mut discrete = Vec::new();
    let mut idx = 5usize;
    while idx + 1 < resp.len() {
        let v = u16::from_be_bytes([resp[idx], resp[idx + 1]]);
        idx += 2;
        if v == 0 {
            break;
        }
        if v >= 0xE000 {
            let s = v - 0xE000;
            if s > 0 {
                step = s;
            }
        } else if (100..=44000).contains(&v) {
            min_dpi = min_dpi.min(v);
            max_dpi = max_dpi.max(v);
            discrete.push(v);
        }
    }
    if min_dpi == u16::MAX || max_dpi == 0 {
        return None;
    }
    Some(LogiDpiRange {
        min_dpi,
        max_dpi,
        step,
        discrete,
    })
}

/// 解析 Logitech HID++ `0x2201` func 2 (`getSensorDpi`) 响应 -> `(current_dpi, default_dpi)`。
pub fn parse_logi_current_dpi(resp: &[u8]) -> Option<(u16, u16)> {
    if resp.len() < 9 {
        return None;
    }
    let cur = u16::from_be_bytes([resp[5], resp[6]]);
    let def = u16::from_be_bytes([resp[7], resp[8]]);
    if !(100..=44000).contains(&cur) {
        return None;
    }
    Some((cur, def))
}

/// 构造 Logitech HID++ `0x2201` func 3 (`setSensorDpi`) 请求帧。
pub fn build_logi_set_dpi_req(
    report_len: usize,
    dev_idx: u8,
    feature_index: u8,
    dpi: u16,
) -> Vec<u8> {
    let mut pkt = vec![0u8; report_len.max(7)];
    pkt[0] = if report_len >= 20 { 0x11 } else { 0x10 };
    pkt[1] = dev_idx;
    pkt[2] = feature_index;
    pkt[3] = (3 << 4) | 0x0A; // func 3, sw_id=0x0A
    pkt[4] = 0; // sensor 0
    pkt[5..7].copy_from_slice(&dpi.to_be_bytes());
    pkt
}

// ── Razer 91B DPI (`0x85` 读 / `0x05` 写) ───────────────────────────────────

pub fn razer_checksum(frame: &[u8]) -> u8 {
    if frame.len() < 90 {
        return 0;
    }
    frame[3..89].iter().fold(0u8, |a, &x| a ^ x)
}

pub fn build_razer_get_dpi_req(tx: u8) -> [u8; 91] {
    let mut f = [0u8; 91];
    f[2] = tx;
    f[6] = 7; // data size
    f[7] = 4; // class: DPI
    f[8] = 0x85; // get DPI XY
    f[9] = 0x01; // active variable storage
    f[89] = razer_checksum(&f);
    f
}

pub fn build_razer_set_dpi_req(tx: u8, dpi_x: u16, dpi_y: u16) -> [u8; 91] {
    let mut f = [0u8; 91];
    f[2] = tx;
    f[6] = 7;
    f[7] = 4;
    f[8] = 0x05; // set DPI XY
    f[9] = 0x01;
    f[10..12].copy_from_slice(&dpi_x.to_be_bytes());
    f[12..14].copy_from_slice(&dpi_y.to_be_bytes());
    f[89] = razer_checksum(&f);
    f
}

pub fn parse_razer_dpi_reply(resp: &[u8], expected_cmd: u8) -> Option<(u16, u16)> {
    if resp.len() != 91
        || resp[0] != 0
        || resp[1] != 2
        || resp[7] != 4
        || resp[8] != expected_cmd
        || resp[89] != razer_checksum(resp)
    {
        return None;
    }
    let x = u16::from_be_bytes([resp[10], resp[11]]);
    let y = u16::from_be_bytes([resp[12], resp[13]]);
    if (100..=35000).contains(&x) && (100..=35000).contains(&y) {
        Some((x, y))
    } else {
        None
    }
}

// ── COMPX 17B DPI 读/切档 ───────────────────────────────────────────────────

pub fn build_compx_mem_read(address: u16, count: u8) -> [u8; 17] {
    let mut b = [0u8; 17];
    b[0] = 8;
    b[1] = 8; // read memory
    b[3] = (address >> 8) as u8;
    b[4] = (address & 0xFF) as u8;
    b[5] = count;
    let sum = b[..16].iter().fold(0u8, |a, &x| a.wrapping_add(x));
    b[16] = 85u8.wrapping_sub(sum);
    b
}

pub fn build_compx_mem_write(address: u16, data: &[u8]) -> Option<[u8; 17]> {
    if data.is_empty() || data.len() > 10 {
        return None;
    }
    let mut b = [0u8; 17];
    b[0] = 8;
    b[1] = 7; // write memory
    b[3] = (address >> 8) as u8;
    b[4] = (address & 0xFF) as u8;
    b[5] = data.len() as u8;
    b[6..6 + data.len()].copy_from_slice(data);
    let sum = b[..16].iter().fold(0u8, |a, &x| a.wrapping_add(x));
    b[16] = 85u8.wrapping_sub(sum);
    Some(b)
}

pub fn parse_compx_step50_stage(slot: &[u8]) -> Option<u16> {
    if slot.len() != 4 {
        return None;
    }
    let sum = slot.iter().fold(0u8, |a, &x| a.wrapping_add(x));
    if sum != 85 {
        return None;
    }
    let raw_x = (slot[0] as u16) | (((slot[2] & 0x0C) as u16) << 6);
    let dpi = (raw_x + 1) * 50;
    if (100..=30000).contains(&dpi) {
        Some(dpi)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_logi_dpi_range_and_current() {
        // range: min=200, step=50 (0xE032), max=12000
        let mut list_resp = [0u8; 20];
        list_resp[5..7].copy_from_slice(&200u16.to_be_bytes());
        list_resp[7..9].copy_from_slice(&(0xE000u16 + 50).to_be_bytes());
        list_resp[9..11].copy_from_slice(&12000u16.to_be_bytes());
        let range = parse_logi_dpi_list(&list_resp).unwrap();
        assert_eq!(range.min_dpi, 200);
        assert_eq!(range.max_dpi, 12000);
        assert_eq!(range.step, 50);

        let mut cur_resp = [0u8; 20];
        cur_resp[5..7].copy_from_slice(&1600u16.to_be_bytes());
        cur_resp[7..9].copy_from_slice(&800u16.to_be_bytes());
        assert_eq!(parse_logi_current_dpi(&cur_resp), Some((1600, 800)));
    }

    #[test]
    fn builds_and_parses_razer_and_compx_dpi() {
        let req = build_razer_set_dpi_req(0x1F, 1600, 1600);
        let mut resp = req;
        resp[1] = 2; // success
        resp[89] = razer_checksum(&resp);
        assert_eq!(parse_razer_dpi_reply(&resp, 0x05), Some((1600, 1600)));

        // COMPX step50: 1600 DPI -> raw = 31 (0x1F)
        let mut slot: [u8; 4] = [0x1F, 0x1F, 0x00, 0];
        slot[3] = 85u8.wrapping_sub(slot[0].wrapping_add(slot[1]).wrapping_add(slot[2]));
        assert_eq!(parse_compx_step50_stage(&slot), Some(1600));
    }
}
