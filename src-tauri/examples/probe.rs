use std::time::{Duration, Instant};

use hidapi::HidApi;
use vibe_key_configurer_lib::protocol::{
    frames::{self, DecodedFrame},
    tea, PID, VENDOR_USAGE, VENDOR_USAGE_PAGE, VID,
};

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect::<Vec<_>>()
        .join(" ")
}

fn query(
    dev: &hidapi::HidDevice,
    label: &str,
    req: [u8; 64],
    expected_cmd: u8,
    expected_grp: u8,
    expected_op: u8,
) -> Option<[u8; 60]> {
    let report = tea::encode_report(&req);
    if let Err(e) = dev.write(&report) {
        println!("[ERR] {label}: write failed: {e}");
        return None;
    }

    let deadline = Instant::now() + Duration::from_millis(600);
    let mut buf = [0u8; 64];
    while Instant::now() < deadline {
        let remaining = deadline
            .saturating_duration_since(Instant::now())
            .as_millis() as i32;
        if remaining <= 0 {
            break;
        }
        match dev.read_timeout(&mut buf, remaining.min(100)) {
            Ok(n) if n > 0 => {
                let pt = tea::decode_report(&buf[..n]);
                if let DecodedFrame::Reply {
                    cmd,
                    grp,
                    opcode,
                    status,
                    payload,
                } = frames::parse_frame(&pt)
                {
                    if cmd == expected_cmd && grp == expected_grp && opcode == expected_op {
                        println!(
                            "[OK]  {label:<22} status=0x{status:02x} payload={}",
                            hex(&payload[..24])
                        );
                        return Some(payload);
                    } else {
                        println!(
                            "      (other reply cmd=0x{cmd:02x} grp=0x{grp:02x} op=0x{opcode:02x} st=0x{status:02x})"
                        );
                    }
                }
            }
            Ok(_) => {}
            Err(e) => {
                println!("[ERR] {label}: read failed: {e}");
                return None;
            }
        }
    }
    println!("[TMO] {label:<22} (no reply - device may be asleep/offline)");
    None
}

fn main() {
    let api = HidApi::new().expect("Failed to init HidApi");

    println!("Scanning for AU05 (VID=0x{:04X}, PID=0x{:04X})...", VID, PID);
    let mut target_path = None;
    for info in api.device_list() {
        if info.vendor_id() == VID && info.product_id() == PID {
            println!(
                "  Found HID: usage_page=0x{:04X} usage=0x{:04X} interface={} product={:?} serial={:?}",
                info.usage_page(),
                info.usage(),
                info.interface_number(),
                info.product_string(),
                info.serial_number()
            );
            if info.usage_page() == VENDOR_USAGE_PAGE && info.usage() == VENDOR_USAGE {
                target_path = Some(info.path().to_owned());
            }
        }
    }

    let path = match target_path {
        Some(p) => p,
        None => {
            eprintln!("AU05 vendor interface (0xFFFC/0x0001) not found!");
            std::process::exit(1);
        }
    };

    let dev = api
        .open_path(&path)
        .expect("Failed to open AU05 vendor interface (check Input Monitoring permission)");
    println!("Opened AU05 vendor interface!\n");

    if let Some(p) = query(&dev, "dongle_online", frames::cmd_dongle_online(), 0x06, 0x03, 0x0A) {
        println!("      => online = {}", p[0] == 0x01);
    }
    if let Some(p) = query(&dev, "dongle_version", frames::cmd_dongle_version(), 0x06, 0x02, 0x03) {
        println!("      => dongle fw = {:?}", frames::parse_version(&p));
    }
    if let Some(p) = query(&dev, "device_version", frames::cmd_device_version(), 0x01, 0x04, 0x04) {
        println!("      => device fw = {:?}", frames::parse_version(&p));
    }
    if let Some(p) = query(&dev, "battery", frames::cmd_battery(), 0x01, 0x01, 0x02) {
        println!("      => battery = {:?}", frames::parse_battery(&p));
    }
    if let Some(p) = query(&dev, "standby_time", frames::cmd_get_standby_time(), 0x01, 0x01, 0x2C) {
        println!("      => standby = {:?}s", frames::parse_u32_le(&p));
    }
    if let Some(p) = query(&dev, "sleep_time", frames::cmd_get_sleep_time(), 0x01, 0x01, 0x42) {
        println!("      => sleep = {:?}s", frames::parse_u32_le(&p));
    }
    let _ = query(&dev, "indicator_all", frames::cmd_get_indicator_all(), 0x01, 0x0B, 0x88);
    let _ = query(&dev, "indicator_breathe", frames::cmd_get_indicator_breathe(), 0x01, 0x01, 0x43);
    let _ = query(&dev, "mic_enable", frames::cmd_get_mic_enable(), 0x01, 0x01, 0x2A);
    let _ = query(&dev, "mic_nr", frames::cmd_get_mic_nr(), 0x01, 0x01, 0x90);
    let _ = query(&dev, "mic_ui_flick", frames::cmd_get_mic_ui_flick(), 0x01, 0x06, 0x24);

    println!("\nOnboard key slots:");
    for idx in 0..6u8 {
        if let Some(p) = query(
            &dev,
            &format!("onboard_key[{idx}]"),
            frames::cmd_get_onboard_shortcut(idx),
            0x01,
            0x06,
            0x50,
        ) {
            println!("      => {:?}", frames::parse_onboard_shortcut(&p));
        }
    }
}
