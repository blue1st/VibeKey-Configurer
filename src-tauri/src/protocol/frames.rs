use serde::{Deserialize, Serialize};

use super::tea::PLAINTEXT_LEN;

/// Physical control indices reported by AU05.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlId {
    KeyTop = 0,
    KeyMiddle = 1,
    KeyBottom = 2,
    KnobPress = 3,
    KnobCw = 4,
    KnobCcw = 5,
}

impl ControlId {
    pub const ALL: [ControlId; 6] = [
        ControlId::KeyTop,
        ControlId::KeyMiddle,
        ControlId::KeyBottom,
        ControlId::KnobPress,
        ControlId::KnobCw,
        ControlId::KnobCcw,
    ];

    pub fn from_index(idx: u8) -> Option<Self> {
        match idx {
            0 => Some(Self::KeyTop),
            1 => Some(Self::KeyMiddle),
            2 => Some(Self::KeyBottom),
            3 => Some(Self::KnobPress),
            4 => Some(Self::KnobCw),
            5 => Some(Self::KnobCcw),
            _ => None,
        }
    }

    pub fn index(self) -> u8 {
        self as u8
    }

    pub fn is_rotation(self) -> bool {
        matches!(self, Self::KnobCw | Self::KnobCcw)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::KeyTop => "Key 1 (Top)",
            Self::KeyMiddle => "Key 2 (Middle)",
            Self::KeyBottom => "Key 3 (Bottom)",
            Self::KnobPress => "Knob Press",
            Self::KnobCw => "Knob Right (CW)",
            Self::KnobCcw => "Knob Left (CCW)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryInfo {
    pub voltage_mv: u16,
    pub percent: u8,
    pub charging: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndicatorSettings {
    /// 0 = Off, 1 = All On, 2 = Work Mode
    pub mode: u8,
    /// 0..=20 raw brightness level in All On mode
    pub all_on_brightness: u8,
    /// Per-LED mode in Work Mode: [Key1, Key2, Key3, Knob] (0 = Off, 1 = Solid, 2 = Breathing)
    pub led_types: [u8; 4],
    pub breathe_enabled: Option<bool>,
    pub raw_bytes: Vec<u8>,
}

/// Default 24-byte AU05 lighting record used when hardware state has not been read yet.
/// Layout: [mask, focus, mode, all_on_brightness(0..=20), 4 * [type, workTime, breatheLevel, breatheBright, alwaysOnBright]]
pub const DEFAULT_INDICATOR_RECORD: [u8; 24] = [
    0x00, 0x00, 0x02, 0x0C,
    0x00, 0x0A, 0x02, 0x0F, 0x0F,
    0x00, 0x0A, 0x02, 0x0F, 0x0F,
    0x00, 0x0A, 0x02, 0x0F, 0x0F,
    0x01, 0x0A, 0x02, 0x0F, 0x0F,
];

/// Single-bit field masks accepted by AU05 firmware on opcode 0x0B / 0x88 write (0x04).
pub const LED_MASK_MODE: u8 = 0x01;
pub const LED_MASK_ALL_ON_BRIGHTNESS: u8 = 0x02;
pub const LED_MASK_TYPE: u8 = 0x04;
pub const LED_MASK_BREATHE_BRIGHTNESS: u8 = 0x20;
pub const LED_MASK_ALWAYS_ON_BRIGHTNESS: u8 = 0x40;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnboardKeyEntry {
    /// 0x02 = keyboard key, 0x03 = modifier
    pub page: u8,
    pub sign: bool,
    pub usage: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawKeyNotice {
    pub control: ControlId,
    pub pressed: bool,
    pub logical_code: u8,
}

#[derive(Debug, Clone)]
pub enum DecodedFrame {
    Reply {
        cmd: u8,
        grp: u8,
        opcode: u8,
        status: u8,
        payload: [u8; PLAINTEXT_LEN - 4],
    },
    KeyNotice(RawKeyNotice),
    HeartbeatNotice,
    Unknown([u8; PLAINTEXT_LEN]),
}

pub fn build_frame(b0: u8, b1: u8, b2: u8, b3: u8, payload: &[u8]) -> [u8; PLAINTEXT_LEN] {
    let mut frame = [0u8; PLAINTEXT_LEN];
    frame[0] = b0;
    frame[1] = b1;
    frame[2] = b2;
    frame[3] = b3;
    let copy_len = payload.len().min(PLAINTEXT_LEN - 4);
    frame[4..4 + copy_len].copy_from_slice(&payload[..copy_len]);
    frame
}

// --- Frame Builders ---

pub fn cmd_dongle_online() -> [u8; PLAINTEXT_LEN] {
    build_frame(0x06, 0x03, 0x0A, 0x01, &[])
}

pub fn cmd_dongle_version() -> [u8; PLAINTEXT_LEN] {
    build_frame(0x06, 0x02, 0x03, 0x01, &[])
}

pub fn cmd_device_version() -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x04, 0x04, 0x01, &[])
}

pub fn cmd_battery() -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x01, 0x02, 0x01, &[])
}

pub fn cmd_heartbeat() -> [u8; PLAINTEXT_LEN] {
    build_frame(0x06, 0x01, 0x23, 0x00, &[0x01])
}

pub fn cmd_software_online(online: bool) -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x01, 0x10, 0x00, &[if online { 0x03 } else { 0x00 }])
}

pub fn cmd_get_standby_time() -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x01, 0x2C, 0x01, &[])
}

pub fn cmd_set_standby_time(seconds: u32) -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x01, 0x2C, 0x04, &seconds.to_le_bytes())
}

pub fn cmd_get_sleep_time() -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x01, 0x42, 0x01, &[])
}

pub fn cmd_set_sleep_time(seconds: u32) -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x01, 0x42, 0x04, &seconds.to_le_bytes())
}

pub fn cmd_get_indicator_all() -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x0B, 0x88, 0x01, &[])
}

/// Builds a compliant 28-byte AU05 lighting write frame carrying the full 24-byte record
/// with a single-bit `mask` and target `focus_index` (0..=3).
pub fn cmd_write_indicator(record: &[u8; 24], mask: u8, focus_index: u8) -> [u8; PLAINTEXT_LEN] {
    let mut payload = *record;
    payload[0] = mask;
    payload[1] = focus_index.min(3);
    build_frame(0x01, 0x0B, 0x88, 0x04, &payload)
}

pub fn cmd_set_led_mode(record: &[u8; 24], mode: u8) -> [u8; PLAINTEXT_LEN] {
    let mut next = *record;
    next[2] = mode.min(2);
    cmd_write_indicator(&next, LED_MASK_MODE, 0)
}

pub fn cmd_set_led_brightness(record: &[u8; 24], level: u8) -> [u8; PLAINTEXT_LEN] {
    let mut next = *record;
    next[3] = level.min(20);
    cmd_write_indicator(&next, LED_MASK_ALL_ON_BRIGHTNESS, 0)
}

pub fn cmd_get_indicator_breathe() -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x01, 0x43, 0x01, &[])
}

pub fn cmd_set_indicator_breathe(enabled: bool) -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x01, 0x43, 0x04, &[if enabled { 1 } else { 0 }])
}

pub fn cmd_get_mic_enable() -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x01, 0x2A, 0x01, &[])
}

pub fn cmd_set_mic_enable(enabled: bool) -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x01, 0x2A, 0x04, &[if enabled { 1 } else { 0 }])
}

pub fn cmd_get_mic_nr() -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x01, 0x90, 0x01, &[])
}

pub fn cmd_set_mic_nr(level: u8, low: u16, high: u16) -> [u8; PLAINTEXT_LEN] {
    let mut payload = [0u8; 5];
    payload[0] = level;
    payload[1..3].copy_from_slice(&low.to_le_bytes());
    payload[3..5].copy_from_slice(&high.to_le_bytes());
    build_frame(0x01, 0x01, 0x90, 0x04, &payload)
}

pub fn cmd_get_mic_ui_flick() -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x06, 0x24, 0x01, &[])
}

pub fn cmd_set_mic_ui_flick(enabled: bool) -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x06, 0x24, 0x02, &[if enabled { 1 } else { 0 }])
}

pub fn cmd_get_onboard_shortcut(index: u8) -> [u8; PLAINTEXT_LEN] {
    build_frame(0x01, 0x06, 0x50, 0x01, &[index])
}

pub fn cmd_set_onboard_shortcut(index: u8, entries: &[OnboardKeyEntry]) -> [u8; PLAINTEXT_LEN] {
    let max_entries = entries.len().min(16);
    let mut payload = Vec::with_capacity(3 + max_entries * 2);
    payload.push(index);
    payload.push(0x01);
    payload.push(max_entries as u8);
    for entry in &entries[..max_entries] {
        let page_and_sign = (entry.page & 0x7F) | (if entry.sign { 0x80 } else { 0x00 });
        payload.push(page_and_sign);
        payload.push(entry.usage);
    }
    build_frame(0x01, 0x06, 0x50, 0x04, &payload)
}

pub fn cmd_set_button_fixed_function(index: u8, func_index: u32) -> [u8; PLAINTEXT_LEN] {
    let mut payload = [0u8; 6];
    payload[0] = 0x00;
    payload[1] = index;
    payload[2..6].copy_from_slice(&func_index.to_le_bytes());
    build_frame(0x01, 0x06, 0x10, 0x04, &payload)
}

// --- Parsers ---

pub fn parse_frame(pt: &[u8; PLAINTEXT_LEN]) -> DecodedFrame {
    let cmd = pt[0] & 0x1F;
    let is_reply = (pt[0] & 0x80) != 0 || (pt[3] & 0x10) != 0;

    if cmd == 0x0B {
        if pt[1] == 0x10 {
            if let Some(control) = ControlId::from_index(pt[4]) {
                return DecodedFrame::KeyNotice(RawKeyNotice {
                    control,
                    pressed: pt[3] != 0,
                    logical_code: pt[2],
                });
            }
        } else if pt[1] == 0x7B {
            return DecodedFrame::HeartbeatNotice;
        }
    }

    if is_reply {
        let mut payload = [0u8; PLAINTEXT_LEN - 4];
        payload.copy_from_slice(&pt[4..]);
        return DecodedFrame::Reply {
            cmd,
            grp: pt[1],
            opcode: pt[2],
            status: pt[3],
            payload,
        };
    }

    DecodedFrame::Unknown(*pt)
}

pub fn parse_battery(payload: &[u8]) -> Option<BatteryInfo> {
    if payload.len() < 7 {
        return None;
    }
    let voltage_mv = u16::from_le_bytes([payload[0], payload[1]]);
    let percent_raw = u16::from_le_bytes([payload[2], payload[3]]);
    if voltage_mv == 0 || percent_raw > 100 {
        return None;
    }
    let charging_raw = payload[6];
    if charging_raw > 1 {
        return None;
    }
    Some(BatteryInfo {
        voltage_mv,
        percent: percent_raw as u8,
        charging: charging_raw == 1,
    })
}

pub fn parse_version(payload: &[u8]) -> Option<String> {
    // Version bytes are typically at payload offsets 6, 7, 8 (or scan for first non-zero triplet)
    if payload.len() >= 9 && (payload[6] != 0 || payload[7] != 0 || payload[8] != 0) {
        return Some(format!("{}.{}.{}", payload[6], payload[7], payload[8]));
    }
    if payload.len() >= 3 && (payload[0] != 0 || payload[1] != 0 || payload[2] != 0) {
        return Some(format!("{}.{}.{}", payload[0], payload[1], payload[2]));
    }
    None
}

pub fn parse_u32_le(payload: &[u8]) -> Option<u32> {
    if payload.len() < 4 {
        return None;
    }
    Some(u32::from_le_bytes([
        payload[0], payload[1], payload[2], payload[3],
    ]))
}

pub fn parse_onboard_shortcut(payload: &[u8]) -> Vec<OnboardKeyEntry> {
    // Reply: payload[0] = index, payload[1] = 0x01, payload[2] = count, payload[3..] = pairs
    if payload.len() < 3 {
        return vec![];
    }
    let count = (payload[2] as usize).min(16);
    let mut entries = Vec::with_capacity(count);
    for i in 0..count {
        let off = 3 + i * 2;
        if off + 1 >= payload.len() {
            break;
        }
        let b = payload[off];
        let usage = payload[off + 1];
        entries.push(OnboardKeyEntry {
            page: b & 0x7F,
            sign: (b & 0x80) != 0,
            usage,
        });
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onboard_modifier_wire_roundtrip() {
        // LShift (page=3, sign=true, mask=0x02) + M (page=2, sign=false, usage=0x10)
        let entries = vec![
            OnboardKeyEntry {
                page: 0x03,
                sign: true,
                usage: 0x02,
            },
            OnboardKeyEntry {
                page: 0x02,
                sign: false,
                usage: 0x10,
            },
        ];
        let frame = cmd_set_onboard_shortcut(0, &entries);
        assert_eq!(&frame[0..11], &[0x01, 0x06, 0x50, 0x04, 0x00, 0x01, 0x02, 0x83, 0x02, 0x02, 0x10]);

        let parsed = parse_onboard_shortcut(&frame[4..]);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].page, 0x03);
        assert!(parsed[0].sign);
        assert_eq!(parsed[0].usage, 0x02);
        assert_eq!(parsed[1].page, 0x02);
        assert!(!parsed[1].sign);
        assert_eq!(parsed[1].usage, 0x10);
    }

    #[test]
    fn indicator_single_mask_preserves_full_record() {
        let mut rec = DEFAULT_INDICATOR_RECORD;
        rec[2] = 2;
        rec[3] = 18;
        rec[4 + 5 * 3] = 2; // Knob breathe
        let frame = cmd_write_indicator(&rec, LED_MASK_TYPE, 3);
        assert_eq!(&frame[0..8], &[0x01, 0x0B, 0x88, 0x04, 0x04, 0x03, 0x02, 0x12]);
        assert_eq!(frame[4 + 4 + 5 * 3], 2);
        assert_eq!(frame[4 + 4 + 5 * 3 + 3], 15);
    }

    #[test]
    fn parse_battery_rejects_zero_voltage_and_invalid_values() {
        // Valid 4120 mV (0x1018), 85% (0x0055), not charging
        let valid = [0x18, 0x10, 0x55, 0x00, 0x00, 0x00, 0x00];
        let info = parse_battery(&valid).expect("valid battery payload");
        assert_eq!(info.voltage_mv, 4120);
        assert_eq!(info.percent, 85);
        assert!(!info.charging);

        // Zero voltage dummy payload (e.g. 0 mV, 100%) must be rejected
        let zero_mv = [0x00, 0x00, 0x64, 0x00, 0x00, 0x00, 0x00];
        assert!(parse_battery(&zero_mv).is_none());

        // Out-of-range percent
        let bad_pct = [0x18, 0x10, 0x65, 0x00, 0x00, 0x00, 0x00];
        assert!(parse_battery(&bad_pct).is_none());

        // Out-of-range charging flag
        let bad_chg = [0x18, 0x10, 0x50, 0x00, 0x00, 0x00, 0x02];
        assert!(parse_battery(&bad_chg).is_none());
    }
}
