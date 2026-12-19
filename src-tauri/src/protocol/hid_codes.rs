// USB HID Usage ID <-> key name <-> macOS CGKeyCode mapping tables.

#[derive(Debug, Clone, Copy)]
pub struct KeyDef {
    pub name: &'static str,
    pub label: &'static str,
    pub hid_usage: u8,
    pub is_modifier: bool,
    pub mac_keycode: Option<u16>,
}

pub const KEY_DEFS: &[KeyDef] = &[
    // Letters
    KeyDef { name: "A", label: "A", hid_usage: 0x04, is_modifier: false, mac_keycode: Some(0x00) },
    KeyDef { name: "B", label: "B", hid_usage: 0x05, is_modifier: false, mac_keycode: Some(0x0B) },
    KeyDef { name: "C", label: "C", hid_usage: 0x06, is_modifier: false, mac_keycode: Some(0x08) },
    KeyDef { name: "D", label: "D", hid_usage: 0x07, is_modifier: false, mac_keycode: Some(0x02) },
    KeyDef { name: "E", label: "E", hid_usage: 0x08, is_modifier: false, mac_keycode: Some(0x0E) },
    KeyDef { name: "F", label: "F", hid_usage: 0x09, is_modifier: false, mac_keycode: Some(0x03) },
    KeyDef { name: "G", label: "G", hid_usage: 0x0A, is_modifier: false, mac_keycode: Some(0x05) },
    KeyDef { name: "H", label: "H", hid_usage: 0x0B, is_modifier: false, mac_keycode: Some(0x04) },
    KeyDef { name: "I", label: "I", hid_usage: 0x0C, is_modifier: false, mac_keycode: Some(0x22) },
    KeyDef { name: "J", label: "J", hid_usage: 0x0D, is_modifier: false, mac_keycode: Some(0x26) },
    KeyDef { name: "K", label: "K", hid_usage: 0x0E, is_modifier: false, mac_keycode: Some(0x28) },
    KeyDef { name: "L", label: "L", hid_usage: 0x0F, is_modifier: false, mac_keycode: Some(0x25) },
    KeyDef { name: "M", label: "M", hid_usage: 0x10, is_modifier: false, mac_keycode: Some(0x2E) },
    KeyDef { name: "N", label: "N", hid_usage: 0x11, is_modifier: false, mac_keycode: Some(0x2D) },
    KeyDef { name: "O", label: "O", hid_usage: 0x12, is_modifier: false, mac_keycode: Some(0x1F) },
    KeyDef { name: "P", label: "P", hid_usage: 0x13, is_modifier: false, mac_keycode: Some(0x23) },
    KeyDef { name: "Q", label: "Q", hid_usage: 0x14, is_modifier: false, mac_keycode: Some(0x0C) },
    KeyDef { name: "R", label: "R", hid_usage: 0x15, is_modifier: false, mac_keycode: Some(0x0F) },
    KeyDef { name: "S", label: "S", hid_usage: 0x16, is_modifier: false, mac_keycode: Some(0x01) },
    KeyDef { name: "T", label: "T", hid_usage: 0x17, is_modifier: false, mac_keycode: Some(0x11) },
    KeyDef { name: "U", label: "U", hid_usage: 0x18, is_modifier: false, mac_keycode: Some(0x20) },
    KeyDef { name: "V", label: "V", hid_usage: 0x19, is_modifier: false, mac_keycode: Some(0x09) },
    KeyDef { name: "W", label: "W", hid_usage: 0x1A, is_modifier: false, mac_keycode: Some(0x0D) },
    KeyDef { name: "X", label: "X", hid_usage: 0x1B, is_modifier: false, mac_keycode: Some(0x07) },
    KeyDef { name: "Y", label: "Y", hid_usage: 0x1C, is_modifier: false, mac_keycode: Some(0x10) },
    KeyDef { name: "Z", label: "Z", hid_usage: 0x1D, is_modifier: false, mac_keycode: Some(0x06) },
    // Digits
    KeyDef { name: "1", label: "1", hid_usage: 0x1E, is_modifier: false, mac_keycode: Some(0x12) },
    KeyDef { name: "2", label: "2", hid_usage: 0x1F, is_modifier: false, mac_keycode: Some(0x13) },
    KeyDef { name: "3", label: "3", hid_usage: 0x20, is_modifier: false, mac_keycode: Some(0x14) },
    KeyDef { name: "4", label: "4", hid_usage: 0x21, is_modifier: false, mac_keycode: Some(0x15) },
    KeyDef { name: "5", label: "5", hid_usage: 0x22, is_modifier: false, mac_keycode: Some(0x17) },
    KeyDef { name: "6", label: "6", hid_usage: 0x23, is_modifier: false, mac_keycode: Some(0x16) },
    KeyDef { name: "7", label: "7", hid_usage: 0x24, is_modifier: false, mac_keycode: Some(0x1A) },
    KeyDef { name: "8", label: "8", hid_usage: 0x25, is_modifier: false, mac_keycode: Some(0x1C) },
    KeyDef { name: "9", label: "9", hid_usage: 0x26, is_modifier: false, mac_keycode: Some(0x19) },
    KeyDef { name: "0", label: "0", hid_usage: 0x27, is_modifier: false, mac_keycode: Some(0x1D) },
    // Control & editing
    KeyDef { name: "Return", label: "Enter ↩", hid_usage: 0x28, is_modifier: false, mac_keycode: Some(0x24) },
    KeyDef { name: "Escape", label: "Esc ⎋", hid_usage: 0x29, is_modifier: false, mac_keycode: Some(0x35) },
    KeyDef { name: "Backspace", label: "Delete ⌫", hid_usage: 0x2A, is_modifier: false, mac_keycode: Some(0x33) },
    KeyDef { name: "Tab", label: "Tab ⇥", hid_usage: 0x2B, is_modifier: false, mac_keycode: Some(0x30) },
    KeyDef { name: "Space", label: "Space ␣", hid_usage: 0x2C, is_modifier: false, mac_keycode: Some(0x31) },
    KeyDef { name: "Minus", label: "-", hid_usage: 0x2D, is_modifier: false, mac_keycode: Some(0x1B) },
    KeyDef { name: "Equal", label: "=", hid_usage: 0x2E, is_modifier: false, mac_keycode: Some(0x18) },
    KeyDef { name: "LeftBracket", label: "[", hid_usage: 0x2F, is_modifier: false, mac_keycode: Some(0x21) },
    KeyDef { name: "RightBracket", label: "]", hid_usage: 0x30, is_modifier: false, mac_keycode: Some(0x1E) },
    KeyDef { name: "Backslash", label: "\\", hid_usage: 0x31, is_modifier: false, mac_keycode: Some(0x2A) },
    KeyDef { name: "Semicolon", label: ";", hid_usage: 0x33, is_modifier: false, mac_keycode: Some(0x29) },
    KeyDef { name: "Quote", label: "'", hid_usage: 0x34, is_modifier: false, mac_keycode: Some(0x27) },
    KeyDef { name: "Grave", label: "`", hid_usage: 0x35, is_modifier: false, mac_keycode: Some(0x32) },
    KeyDef { name: "Comma", label: ",", hid_usage: 0x36, is_modifier: false, mac_keycode: Some(0x2B) },
    KeyDef { name: "Period", label: ".", hid_usage: 0x37, is_modifier: false, mac_keycode: Some(0x2F) },
    KeyDef { name: "Slash", label: "/", hid_usage: 0x38, is_modifier: false, mac_keycode: Some(0x2C) },
    // Function keys
    KeyDef { name: "F1", label: "F1", hid_usage: 0x3A, is_modifier: false, mac_keycode: Some(0x7A) },
    KeyDef { name: "F2", label: "F2", hid_usage: 0x3B, is_modifier: false, mac_keycode: Some(0x78) },
    KeyDef { name: "F3", label: "F3", hid_usage: 0x3C, is_modifier: false, mac_keycode: Some(0x63) },
    KeyDef { name: "F4", label: "F4", hid_usage: 0x3D, is_modifier: false, mac_keycode: Some(0x76) },
    KeyDef { name: "F5", label: "F5", hid_usage: 0x3E, is_modifier: false, mac_keycode: Some(0x60) },
    KeyDef { name: "F6", label: "F6", hid_usage: 0x3F, is_modifier: false, mac_keycode: Some(0x61) },
    KeyDef { name: "F7", label: "F7", hid_usage: 0x40, is_modifier: false, mac_keycode: Some(0x62) },
    KeyDef { name: "F8", label: "F8", hid_usage: 0x41, is_modifier: false, mac_keycode: Some(0x64) },
    KeyDef { name: "F9", label: "F9", hid_usage: 0x42, is_modifier: false, mac_keycode: Some(0x65) },
    KeyDef { name: "F10", label: "F10", hid_usage: 0x43, is_modifier: false, mac_keycode: Some(0x6D) },
    KeyDef { name: "F11", label: "F11", hid_usage: 0x44, is_modifier: false, mac_keycode: Some(0x67) },
    KeyDef { name: "F12", label: "F12", hid_usage: 0x45, is_modifier: false, mac_keycode: Some(0x6F) },
    KeyDef { name: "F13", label: "F13", hid_usage: 0x68, is_modifier: false, mac_keycode: Some(0x69) },
    KeyDef { name: "F14", label: "F14", hid_usage: 0x69, is_modifier: false, mac_keycode: Some(0x6B) },
    KeyDef { name: "F15", label: "F15", hid_usage: 0x6A, is_modifier: false, mac_keycode: Some(0x71) },
    KeyDef { name: "F16", label: "F16", hid_usage: 0x6B, is_modifier: false, mac_keycode: Some(0x6A) },
    KeyDef { name: "F17", label: "F17", hid_usage: 0x6C, is_modifier: false, mac_keycode: Some(0x40) },
    KeyDef { name: "F18", label: "F18", hid_usage: 0x6D, is_modifier: false, mac_keycode: Some(0x4F) },
    KeyDef { name: "F19", label: "F19", hid_usage: 0x6E, is_modifier: false, mac_keycode: Some(0x50) },
    KeyDef { name: "F20", label: "F20", hid_usage: 0x6F, is_modifier: false, mac_keycode: Some(0x5A) },
    // Navigation
    KeyDef { name: "Home", label: "Home ↖", hid_usage: 0x4A, is_modifier: false, mac_keycode: Some(0x73) },
    KeyDef { name: "PageUp", label: "Page Up ⇞", hid_usage: 0x4B, is_modifier: false, mac_keycode: Some(0x74) },
    KeyDef { name: "ForwardDelete", label: "Fwd Del ⌦", hid_usage: 0x4C, is_modifier: false, mac_keycode: Some(0x75) },
    KeyDef { name: "End", label: "End ↘", hid_usage: 0x4D, is_modifier: false, mac_keycode: Some(0x77) },
    KeyDef { name: "PageDown", label: "Page Down ⇟", hid_usage: 0x4E, is_modifier: false, mac_keycode: Some(0x79) },
    KeyDef { name: "RightArrow", label: "→", hid_usage: 0x4F, is_modifier: false, mac_keycode: Some(0x7C) },
    KeyDef { name: "LeftArrow", label: "←", hid_usage: 0x50, is_modifier: false, mac_keycode: Some(0x7B) },
    KeyDef { name: "DownArrow", label: "↓", hid_usage: 0x51, is_modifier: false, mac_keycode: Some(0x7D) },
    KeyDef { name: "UpArrow", label: "↑", hid_usage: 0x52, is_modifier: false, mac_keycode: Some(0x7E) },
    // Special macOS Fn / Globe (host-only)
    KeyDef { name: "Fn", label: "Fn / 🌐", hid_usage: 0x00, is_modifier: false, mac_keycode: Some(0x3F) },
    // Modifiers (for onboard combos and standalone modifier holds)
    KeyDef { name: "LeftControl", label: "⌃ Control", hid_usage: 0xE0, is_modifier: true, mac_keycode: Some(0x3B) },
    KeyDef { name: "LeftShift", label: "⇧ Shift", hid_usage: 0xE1, is_modifier: true, mac_keycode: Some(0x38) },
    KeyDef { name: "LeftOption", label: "⌥ Option", hid_usage: 0xE2, is_modifier: true, mac_keycode: Some(0x3A) },
    KeyDef { name: "LeftCommand", label: "⌘ Command", hid_usage: 0xE3, is_modifier: true, mac_keycode: Some(0x37) },
    KeyDef { name: "RightControl", label: "Right ⌃", hid_usage: 0xE4, is_modifier: true, mac_keycode: Some(0x3E) },
    KeyDef { name: "RightShift", label: "Right ⇧", hid_usage: 0xE5, is_modifier: true, mac_keycode: Some(0x3C) },
    KeyDef { name: "RightOption", label: "Right ⌥", hid_usage: 0xE6, is_modifier: true, mac_keycode: Some(0x3D) },
    KeyDef { name: "RightCommand", label: "Right ⌘", hid_usage: 0xE7, is_modifier: true, mac_keycode: Some(0x36) },
];

pub fn find_by_name(name: &str) -> Option<&'static KeyDef> {
    let lower = name.to_ascii_lowercase();
    KEY_DEFS
        .iter()
        .find(|k| k.name.to_ascii_lowercase() == lower)
        .or_else(|| match lower.as_str() {
            "enter" => find_by_name("Return"),
            "esc" => find_by_name("Escape"),
            "del" | "delete" => find_by_name("Backspace"),
            "up" | "arrowup" => find_by_name("UpArrow"),
            "down" | "arrowdown" => find_by_name("DownArrow"),
            "left" | "arrowleft" => find_by_name("LeftArrow"),
            "right" | "arrowright" => find_by_name("RightArrow"),
            "cmd" | "meta" | "super" | "command" => find_by_name("LeftCommand"),
            "ctrl" | "control" => find_by_name("LeftControl"),
            "alt" | "opt" | "option" => find_by_name("LeftOption"),
            "shift" => find_by_name("LeftShift"),
            "globe" => find_by_name("Fn"),
            _ => None,
        })
}

pub fn find_by_hid(usage: u8) -> Option<&'static KeyDef> {
    if usage == 0 {
        return None;
    }
    KEY_DEFS.iter().find(|k| k.hid_usage == usage)
}
