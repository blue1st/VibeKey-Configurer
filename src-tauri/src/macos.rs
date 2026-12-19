use std::process::Command;
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::{MediaAction, Modifier};
use crate::protocol::hid_codes;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningAppInfo {
    pub name: String,
    pub bundle_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionStatus {
    pub accessibility_trusted: bool,
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation};
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    use objc2_app_kit::{
        NSApplicationActivationPolicy, NSEvent, NSEventModifierFlags, NSEventType, NSWorkspace,
    };
    use objc2_foundation::NSPoint;
    use std::ffi::c_void;

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn AXIsProcessTrusted() -> bool;
        fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventCreateScrollWheelEvent(
            source: *const c_void,
            units: u32,
            wheel_count: u32,
            wheel1: i32,
            wheel2: i32,
        ) -> *mut c_void;
        fn CGEventPost(tap: u32, event: *mut c_void);
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    const K_CG_HID_EVENT_TAP: u32 = 0;
    const K_CG_SCROLL_EVENT_UNIT_LINE: u32 = 0;

    pub fn is_accessibility_trusted() -> bool {
        unsafe { AXIsProcessTrusted() }
    }

    pub fn prompt_accessibility_trust() -> bool {
        use core_foundation::base::TCFType;
        use core_foundation::boolean::CFBoolean;
        use core_foundation::dictionary::CFDictionary;
        use core_foundation::string::CFString;

        let key = CFString::new("AXTrustedCheckOptionPrompt");
        let val = CFBoolean::true_value();
        let dict = CFDictionary::from_CFType_pairs(&[(key.as_CFType(), val.as_CFType())]);
        unsafe { AXIsProcessTrustedWithOptions(dict.as_concrete_TypeRef() as *const c_void) }
    }

    pub fn frontmost_app() -> Option<RunningAppInfo> {
        let workspace = NSWorkspace::sharedWorkspace();
        let app = workspace.frontmostApplication()?;
        let bundle_id = app.bundleIdentifier()?.to_string();
        let name = app
            .localizedName()
            .map(|n| n.to_string())
            .unwrap_or_else(|| bundle_id.clone());
        Some(RunningAppInfo { name, bundle_id })
    }

    pub fn running_apps() -> Vec<RunningAppInfo> {
        let workspace = NSWorkspace::sharedWorkspace();
        let apps = workspace.runningApplications();
        let mut list = Vec::new();
        for app in apps.iter() {
            if app.activationPolicy() != NSApplicationActivationPolicy::Regular {
                continue;
            }
            if let Some(bid) = app.bundleIdentifier() {
                let bundle_id = bid.to_string();
                let name = app
                    .localizedName()
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| bundle_id.clone());
                if !list.iter().any(|x: &RunningAppInfo| x.bundle_id == bundle_id) {
                    list.push(RunningAppInfo { name, bundle_id });
                }
            }
        }
        list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        list
    }

    fn modifiers_to_flags(modifiers: &[Modifier]) -> CGEventFlags {
        let mut flags = CGEventFlags::CGEventFlagNull;
        for m in modifiers {
            match m {
                Modifier::Command => flags |= CGEventFlags::CGEventFlagCommand,
                Modifier::Shift => flags |= CGEventFlags::CGEventFlagShift,
                Modifier::Option => flags |= CGEventFlags::CGEventFlagAlternate,
                Modifier::Control => flags |= CGEventFlags::CGEventFlagControl,
                Modifier::Fn => flags |= CGEventFlags::CGEventFlagSecondaryFn,
            }
        }
        flags
    }

    fn new_source() -> Result<CGEventSource, String> {
        CGEventSource::new(CGEventSourceStateID::HIDSystemState)
            .or_else(|_| CGEventSource::new(CGEventSourceStateID::Private))
            .map_err(|_| "Failed to create CGEventSource".to_string())
    }

    pub fn send_key_edge(modifiers: &[Modifier], key_name: &str, pressed: bool) -> Result<(), String> {
        let def = hid_codes::find_by_name(key_name)
            .ok_or_else(|| format!("Unknown key name: {key_name}"))?;
        let keycode = def
            .mac_keycode
            .ok_or_else(|| format!("Key has no macOS keycode: {key_name}"))?;

        let source = new_source()?;
        let mut flags = modifiers_to_flags(modifiers);

        // Special handling for Fn/Globe key and standalone modifier keys
        if def.name == "Fn" {
            if pressed {
                flags |= CGEventFlags::CGEventFlagSecondaryFn;
            } else {
                flags = CGEventFlags::CGEventFlagNull;
            }
        } else if def.is_modifier {
            if pressed {
                match def.name {
                    "LeftCommand" | "RightCommand" => flags |= CGEventFlags::CGEventFlagCommand,
                    "LeftShift" | "RightShift" => flags |= CGEventFlags::CGEventFlagShift,
                    "LeftOption" | "RightOption" => flags |= CGEventFlags::CGEventFlagAlternate,
                    "LeftControl" | "RightControl" => flags |= CGEventFlags::CGEventFlagControl,
                    _ => {}
                }
            } else {
                flags = CGEventFlags::CGEventFlagNull;
            }
        }

        let ev = CGEvent::new_keyboard_event(source, keycode, pressed)
            .map_err(|_| "Failed to create CGEvent".to_string())?;
        ev.set_flags(flags);
        ev.post(CGEventTapLocation::HID);
        Ok(())
    }

    pub fn send_shortcut(modifiers: &[Modifier], key_name: &str) -> Result<(), String> {
        send_key_edge(modifiers, key_name, true)?;
        thread::sleep(Duration::from_millis(12));
        send_key_edge(modifiers, key_name, false)?;
        Ok(())
    }

    pub fn send_media_key(media: MediaAction) -> Result<(), String> {
        // NX_KEYTYPE values from IOKit/hidsystem/ev_keymap.h
        let nx_key: isize = match media {
            MediaAction::VolumeUp => 0,       // NX_KEYTYPE_SOUND_UP
            MediaAction::VolumeDown => 1,     // NX_KEYTYPE_SOUND_DOWN
            MediaAction::BrightnessUp => 2,   // NX_KEYTYPE_BRIGHTNESS_UP
            MediaAction::BrightnessDown => 3, // NX_KEYTYPE_BRIGHTNESS_DOWN
            MediaAction::Mute => 7,           // NX_KEYTYPE_MUTE
            MediaAction::PlayPause => 16,     // NX_KEYTYPE_PLAY
            MediaAction::NextTrack => 17,     // NX_KEYTYPE_NEXT
            MediaAction::PrevTrack => 18,     // NX_KEYTYPE_PREVIOUS
        };

        for is_down in [true, false] {
            let key_state: isize = if is_down { 0x0A } else { 0x0B };
            let flags = NSEventModifierFlags(if is_down { 0x0A00 } else { 0x0B00 });
            let data1: isize = (nx_key << 16) | (key_state << 8);
            let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
                NSEventType::SystemDefined,
                NSPoint::new(0.0, 0.0),
                flags,
                0.0,
                0,
                None,
                8, // NX_SUBTYPE_AUX_CONTROL_BUTTONS
                data1,
                -1,
            );
            if let Some(ev) = event {
                // Access underlying CGEvent via Objective-C msg_send to avoid extra feature bloat
                let cg_ev: *mut c_void = unsafe { objc2::msg_send![&*ev, CGEvent] };
                if !cg_ev.is_null() {
                    unsafe {
                        CGEventPost(K_CG_HID_EVENT_TAP, cg_ev);
                    }
                }
            }
            if is_down {
                thread::sleep(Duration::from_millis(10));
            }
        }
        Ok(())
    }

    pub fn send_scroll(dx: i32, dy: i32) -> Result<(), String> {
        unsafe {
            let ev = CGEventCreateScrollWheelEvent(
                std::ptr::null(),
                K_CG_SCROLL_EVENT_UNIT_LINE,
                2,
                dy,
                dx,
            );
            if ev.is_null() {
                return Err("Failed to create scroll wheel event".into());
            }
            CGEventPost(K_CG_HID_EVENT_TAP, ev);
            CFRelease(ev);
        }
        Ok(())
    }

    pub fn type_text(text: &str) -> Result<(), String> {
        let chars: Vec<char> = text.chars().collect();
        for chunk in chars.chunks(16) {
            let s: String = chunk.iter().collect();
            let source = new_source()?;
            let down = CGEvent::new_keyboard_event(source.clone(), 0, true)
                .map_err(|_| "Failed to create unicode keydown".to_string())?;
            down.set_string(&s);
            down.post(CGEventTapLocation::HID);

            let up = CGEvent::new_keyboard_event(source, 0, false)
                .map_err(|_| "Failed to create unicode keyup".to_string())?;
            up.set_string(&s);
            up.post(CGEventTapLocation::HID);
            thread::sleep(Duration::from_millis(6));
        }
        Ok(())
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;
    pub fn is_accessibility_trusted() -> bool { true }
    pub fn prompt_accessibility_trust() -> bool { true }
    pub fn frontmost_app() -> Option<RunningAppInfo> { None }
    pub fn running_apps() -> Vec<RunningAppInfo> { vec![] }
    pub fn send_key_edge(_modifiers: &[Modifier], _key_name: &str, _pressed: bool) -> Result<(), String> { Ok(()) }
    pub fn send_shortcut(_modifiers: &[Modifier], _key_name: &str) -> Result<(), String> { Ok(()) }
    pub fn send_media_key(_media: MediaAction) -> Result<(), String> { Ok(()) }
    pub fn send_scroll(_dx: i32, _dy: i32) -> Result<(), String> { Ok(()) }
    pub fn type_text(_text: &str) -> Result<(), String> { Ok(()) }
}

pub use imp::*;

pub fn open_privacy_pane(pane: &str) -> Result<(), String> {
    let url = match pane {
        "accessibility" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        }
        "input_monitoring" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"
        }
        _ => "x-apple.systempreferences:com.apple.preference.security",
    };
    Command::new("open")
        .arg(url)
        .spawn()
        .map_err(|e| format!("Failed to open System Settings: {e}"))?;
    Ok(())
}

pub fn open_github_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://github.com/blue1st/VibeKey-Configurer") {
        return Err("Refusing to open unexpected URL".into());
    }
    Command::new("open")
        .arg(url)
        .spawn()
        .map_err(|e| format!("Failed to open URL: {e}"))?;
    Ok(())
}

pub fn run_shell_command(cmd: String) {
    thread::spawn(move || {
        let _ = Command::new("/bin/zsh").arg("-lc").arg(&cmd).spawn();
    });
}
