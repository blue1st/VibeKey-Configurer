use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};

use crate::engine::GestureEngine;
use crate::protocol::frames::{
    self, BatteryInfo, ControlId, DecodedFrame, IndicatorSettings, OnboardKeyEntry, RawKeyNotice,
};
use crate::protocol::{hid_codes, tea, PID, VENDOR_USAGE, VENDOR_USAGE_PAGE, VID};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MicNrSettings {
    pub mic1_low: u8,
    pub mic1_high: u8,
    pub mic2_low: u8,
    pub mic2_high: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnboardSlotInfo {
    pub index: u8,
    pub control: ControlId,
    pub entries: Vec<OnboardKeyEntry>,
    pub display: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeviceSnapshot {
    pub dongle_connected: bool,
    pub device_online: bool,
    pub host_control_enabled: bool,
    pub host_control_active: bool,
    pub idle_paused: bool,
    pub serial_number: Option<String>,
    pub dongle_version: Option<String>,
    pub device_version: Option<String>,
    pub battery: Option<BatteryInfo>,
    pub standby_seconds: Option<u32>,
    pub sleep_seconds: Option<u32>,
    pub indicator: Option<IndicatorSettings>,
    pub mic_enabled: Option<bool>,
    pub mic_nr: Option<MicNrSettings>,
    pub mic_ui_flick: Option<bool>,
    pub onboard_keys: Vec<OnboardSlotInfo>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PacketLogEntry {
    pub timestamp: String,
    pub direction: String, // "TX" or "RX"
    pub kind: String,
    pub hex: String,
}

pub type SnapshotCallback = Arc<dyn Fn(DeviceSnapshot) + Send + Sync>;
pub type KeyNoticeCallback = Arc<dyn Fn(RawKeyNotice) + Send + Sync>;
pub type PacketLogCallback = Arc<dyn Fn(PacketLogEntry) + Send + Sync>;

pub enum DriverCommand {
    RefreshAll(mpsc::Sender<Result<DeviceSnapshot, String>>),
    SetHostControl(bool, mpsc::Sender<Result<(), String>>),
    ResumeKeepalive(mpsc::Sender<Result<(), String>>),
    SetIdlePauseSeconds(u32),
    SetStandbyTime(u32, mpsc::Sender<Result<(), String>>),
    SetSleepTime(u32, mpsc::Sender<Result<(), String>>),
    SetLedMode(u8, mpsc::Sender<Result<(), String>>),
    SetLedBrightness(u8, mpsc::Sender<Result<(), String>>),
    SetLedTypes([u8; 4], u8, mpsc::Sender<Result<(), String>>),
    ApplyWorkLeds([u8; 4], bool, mpsc::Sender<Result<(), String>>),
    SetIndicatorBreathe(bool, mpsc::Sender<Result<(), String>>),
    SetMicEnable(bool, mpsc::Sender<Result<(), String>>),
    SetMicNr(MicNrSettings, mpsc::Sender<Result<(), String>>),
    SetMicUiFlick(bool, mpsc::Sender<Result<(), String>>),
    SetOnboardShortcut(u8, Vec<OnboardKeyEntry>, mpsc::Sender<Result<(), String>>),
    Shutdown(mpsc::Sender<()>),
}

#[derive(Clone)]
pub struct DeviceDriver {
    tx: Sender<DriverCommand>,
    snapshot: Arc<Mutex<DeviceSnapshot>>,
}

impl DeviceDriver {
    pub fn start(
        engine: GestureEngine,
        initial_host_control: bool,
        initial_idle_pause_sec: u32,
        on_snapshot: SnapshotCallback,
        on_key: KeyNoticeCallback,
        on_packet: PacketLogCallback,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(DeviceSnapshot {
            host_control_enabled: initial_host_control,
            ..Default::default()
        }));
        let snapshot_worker = snapshot.clone();

        thread::Builder::new()
            .name("au05-hid-worker".into())
            .spawn(move || {
                worker_loop(
                    rx,
                    snapshot_worker,
                    engine,
                    initial_host_control,
                    initial_idle_pause_sec,
                    on_snapshot,
                    on_key,
                    on_packet,
                );
            })
            .expect("Failed to spawn AU05 HID worker thread");

        Self { tx, snapshot }
    }

    pub fn snapshot(&self) -> DeviceSnapshot {
        self.snapshot.lock().unwrap().clone()
    }

    pub fn send_sync<T, F>(&self, build: F) -> Result<T, String>
    where
        F: FnOnce(mpsc::Sender<Result<T, String>>) -> DriverCommand,
    {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(build(reply_tx))
            .map_err(|_| "HID worker is not running".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(6))
            .map_err(|_| "Timed out waiting for AU05 worker".to_string())?
    }

    pub fn set_idle_pause_seconds(&self, seconds: u32) {
        let _ = self.tx.send(DriverCommand::SetIdlePauseSeconds(seconds));
    }

    /// Ensure Work Mode (2) and apply per-LED states [K1, K2, K3, Knob] (0=Off, 1=Solid, 2=Breathe)
    /// using AU05 single-bit field masks. When `force_retrigger` is true, re-sends type writes for
    /// active LEDs so firmware restarts its workTime breathing duration.
    pub fn apply_work_leds(&self, types: [u8; 4], force_retrigger: bool) -> Result<(), String> {
        self.send_sync(move |tx| DriverCommand::ApplyWorkLeds(types, force_retrigger, tx))
    }

    pub fn shutdown(&self) {
        let (tx, rx) = mpsc::channel();
        if self.tx.send(DriverCommand::Shutdown(tx)).is_ok() {
            let _ = rx.recv_timeout(Duration::from_secs(2));
        }
    }
}

fn hex_short(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take(20)
        .map(|b| format!("{:02x}", b))
        .collect::<Vec<_>>()
        .join(" ")
}

fn format_onboard_entries(entries: &[OnboardKeyEntry]) -> String {
    if entries.is_empty() {
        return "Factory Default".into();
    }
    entries
        .iter()
        .map(|e| {
            if e.page == 0x03 {
                // Modifier bitmask (page=3; left mods have sign=true, right mods sign=false)
                let mut mods = Vec::new();
                if (e.usage & 0x01) != 0 { mods.push("⌃"); }
                if (e.usage & 0x02) != 0 { mods.push("⇧"); }
                if (e.usage & 0x04) != 0 { mods.push("⌥"); }
                if (e.usage & 0x08) != 0 { mods.push("⌘"); }
                if (e.usage & 0x10) != 0 { mods.push("右⌃"); }
                if (e.usage & 0x20) != 0 { mods.push("右⇧"); }
                if (e.usage & 0x40) != 0 { mods.push("右⌥"); }
                if (e.usage & 0x80) != 0 { mods.push("右⌘"); }
                if !mods.is_empty() {
                    return mods.join("+");
                }
            }
            hid_codes::find_by_hid(e.usage)
                .map(|k| k.label.to_string())
                .unwrap_or_else(|| format!("0x{:02X}", e.usage))
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

fn open_au05_vendor(api: &mut HidApi) -> Result<Option<(HidDevice, Option<String>)>, String> {
    api.refresh_devices()
        .map_err(|e| format!("HID refresh failed: {e}"))?;
    for info in api.device_list() {
        if info.vendor_id() == VID
            && info.product_id() == PID
            && info.usage_page() == VENDOR_USAGE_PAGE
            && info.usage() == VENDOR_USAGE
        {
            let serial = info.serial_number().map(|s| s.to_string());
            let dev = api.open_path(info.path()).map_err(|e| {
                format!(
                    "AU05 found but could not open vendor interface (check macOS Input Monitoring permission): {e}"
                )
            })?;
            return Ok(Some((dev, serial)));
        }
    }
    Ok(None)
}

#[allow(clippy::too_many_arguments)]
fn worker_loop(
    rx: Receiver<DriverCommand>,
    snapshot: Arc<Mutex<DeviceSnapshot>>,
    engine: GestureEngine,
    mut host_control_enabled: bool,
    mut idle_pause_sec: u32,
    on_snapshot: SnapshotCallback,
    on_key: KeyNoticeCallback,
    on_packet: PacketLogCallback,
) {
    let mut api = match HidApi::new() {
        Ok(a) => a,
        Err(e) => {
            update_snap(&snapshot, &on_snapshot, |s| {
                s.last_error = Some(format!("HidApi init failed: {e}"));
            });
            return;
        }
    };

    let mut device: Option<HidDevice> = None;
    let mut host_control_active = false;
    let mut idle_paused = false;

    let mut last_connect_try = Instant::now() - Duration::from_secs(10);
    let mut last_heartbeat = Instant::now();
    let mut last_online_poll = Instant::now() - Duration::from_secs(10);
    let mut last_battery_poll = Instant::now() - Duration::from_secs(30);
    let mut last_activity = Instant::now();

    let emit_pkt = |dir: &str, kind: &str, data: &[u8]| {
        on_packet(PacketLogEntry {
            timestamp: chrono::Local::now().format("%H:%M:%S%.3f").to_string(),
            direction: dir.to_string(),
            kind: kind.to_string(),
            hex: hex_short(data),
        });
    };

    loop {
        // 1. Connect if not connected
        if device.is_none() && last_connect_try.elapsed() >= Duration::from_secs(2) {
            last_connect_try = Instant::now();
            match open_au05_vendor(&mut api) {
                Ok(Some((dev, serial))) => {
                    device = Some(dev);
                    idle_paused = false;
                    last_activity = Instant::now();
                    update_snap(&snapshot, &on_snapshot, |s| {
                        s.dongle_connected = true;
                        s.serial_number = serial;
                        s.last_error = None;
                    });

                    if let Some(d) = device.as_ref() {
                        let _ = refresh_full_state(d, &snapshot, &on_snapshot, &emit_pkt);
                        if host_control_enabled {
                            if enter_host_online(d, &emit_pkt).is_ok() {
                                host_control_active = true;
                                last_heartbeat = Instant::now();
                                update_snap(&snapshot, &on_snapshot, |s| {
                                    s.host_control_active = true;
                                    s.idle_paused = false;
                                });
                            }
                        }
                    }
                }
                Ok(None) => {
                    update_snap(&snapshot, &on_snapshot, |s| {
                        if s.dongle_connected
                            || s.device_online
                            || s.battery.is_some()
                            || s.last_error.is_some()
                        {
                            s.dongle_connected = false;
                            s.device_online = false;
                            s.host_control_active = false;
                            s.idle_paused = false;
                            s.battery = None;
                            s.last_error = None;
                        }
                    });
                }
                Err(err) => {
                    update_snap(&snapshot, &on_snapshot, |s| {
                        s.dongle_connected = false;
                        s.device_online = false;
                        s.host_control_active = false;
                        s.idle_paused = false;
                        s.battery = None;
                        s.last_error = Some(err);
                    });
                }
            }
        }

        // 2. Drain pending commands
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                DriverCommand::Shutdown(reply) => {
                    engine.release_all_holds();
                    if let Some(d) = device.as_ref() {
                        if host_control_active {
                            let _ = leave_host_online(d, &emit_pkt);
                        }
                    }
                    let _ = reply.send(());
                    return;
                }
                DriverCommand::SetIdlePauseSeconds(secs) => {
                    idle_pause_sec = secs;
                    if secs == 0 && idle_paused {
                        idle_paused = false;
                        last_activity = Instant::now();
                        if host_control_enabled {
                            if let Some(d) = device.as_ref() {
                                if enter_host_online(d, &emit_pkt).is_ok() {
                                    host_control_active = true;
                                }
                            }
                        }
                        update_snap(&snapshot, &on_snapshot, |s| {
                            s.idle_paused = false;
                            s.host_control_active = host_control_active;
                        });
                    }
                }
                DriverCommand::SetHostControl(enabled, reply) => {
                    host_control_enabled = enabled;
                    idle_paused = false;
                    last_activity = Instant::now();
                    let res = if let Some(d) = device.as_ref() {
                        if enabled {
                            enter_host_online(d, &emit_pkt).map(|_| {
                                host_control_active = true;
                                last_heartbeat = Instant::now();
                            })
                        } else {
                            engine.release_all_holds();
                            leave_host_online(d, &emit_pkt).map(|_| {
                                host_control_active = false;
                            })
                        }
                    } else {
                        host_control_active = false;
                        Ok(())
                    };
                    update_snap(&snapshot, &on_snapshot, |s| {
                        s.host_control_enabled = host_control_enabled;
                        s.host_control_active = host_control_active;
                        s.idle_paused = false;
                    });
                    let _ = reply.send(res);
                }
                DriverCommand::ResumeKeepalive(reply) => {
                    idle_paused = false;
                    last_activity = Instant::now();
                    let res = if let Some(d) = device.as_ref() {
                        if host_control_enabled {
                            enter_host_online(d, &emit_pkt).map(|_| {
                                host_control_active = true;
                                last_heartbeat = Instant::now();
                            })
                        } else {
                            Ok(())
                        }
                    } else {
                        Err("AU05 is not connected".into())
                    };
                    update_snap(&snapshot, &on_snapshot, |s| {
                        s.idle_paused = false;
                        s.host_control_active = host_control_active;
                    });
                    let _ = reply.send(res);
                }
                DriverCommand::RefreshAll(reply) => {
                    let res = if let Some(d) = device.as_ref() {
                        last_activity = Instant::now();
                        refresh_full_state(d, &snapshot, &on_snapshot, &emit_pkt)
                            .map(|_| snapshot.lock().unwrap().clone())
                    } else {
                        Err("AU05 dongle not connected".into())
                    };
                    let _ = reply.send(res);
                }
                DriverCommand::SetStandbyTime(secs, reply) => {
                    let res = write_and_refresh(
                        device.as_ref(),
                        "set_standby",
                        frames::cmd_set_standby_time(secs),
                        &emit_pkt,
                        || {
                            update_snap(&snapshot, &on_snapshot, |s| {
                                s.standby_seconds = Some(secs);
                            });
                        },
                    );
                    let _ = reply.send(res);
                }
                DriverCommand::SetSleepTime(secs, reply) => {
                    let res = write_and_refresh(
                        device.as_ref(),
                        "set_sleep",
                        frames::cmd_set_sleep_time(secs),
                        &emit_pkt,
                        || {
                            update_snap(&snapshot, &on_snapshot, |s| {
                                s.sleep_seconds = Some(secs);
                            });
                        },
                    );
                    let _ = reply.send(res);
                }
                DriverCommand::SetLedMode(mode, reply) => {
                    let rec = current_indicator_record(&snapshot);
                    let res = write_and_refresh(
                        device.as_ref(),
                        "set_led_mode",
                        frames::cmd_set_led_mode(&rec, mode),
                        &emit_pkt,
                        || {
                            if let Some(d) = device.as_ref() {
                                thread::sleep(Duration::from_millis(60));
                                read_indicator_into_snap(d, &snapshot, &on_snapshot, &emit_pkt);
                            }
                        },
                    );
                    let _ = reply.send(res);
                }
                DriverCommand::SetLedBrightness(level, reply) => {
                    let rec = current_indicator_record(&snapshot);
                    let res = write_and_refresh(
                        device.as_ref(),
                        "set_led_brightness",
                        frames::cmd_set_led_brightness(&rec, level),
                        &emit_pkt,
                        || {
                            if let Some(d) = device.as_ref() {
                                thread::sleep(Duration::from_millis(60));
                                read_indicator_into_snap(d, &snapshot, &on_snapshot, &emit_pkt);
                            }
                        },
                    );
                    let _ = reply.send(res);
                }
                DriverCommand::SetLedTypes(types, focus, reply) => {
                    let res = if let Some(d) = device.as_ref() {
                        let r = apply_work_leds_to_device(
                            d,
                            &snapshot,
                            &on_snapshot,
                            &emit_pkt,
                            types,
                            true,
                            Some(focus),
                        );
                        if r.is_ok() {
                            thread::sleep(Duration::from_millis(60));
                            read_indicator_into_snap(d, &snapshot, &on_snapshot, &emit_pkt);
                        }
                        r
                    } else {
                        Err("AU05 is not connected".into())
                    };
                    let _ = reply.send(res);
                }
                DriverCommand::ApplyWorkLeds(types, force_retrigger, reply) => {
                    let res = if let Some(d) = device.as_ref() {
                        let is_online = snapshot.lock().unwrap().device_online;
                        if !is_online {
                            Err("AU05 is offline or in standby".into())
                        } else {
                            apply_work_leds_to_device(
                                d,
                                &snapshot,
                                &on_snapshot,
                                &emit_pkt,
                                types,
                                force_retrigger,
                                None,
                            )
                        }
                    } else {
                        Err("AU05 is not connected".into())
                    };
                    let _ = reply.send(res);
                }
                DriverCommand::SetIndicatorBreathe(enabled, reply) => {
                    let res = write_and_refresh(
                        device.as_ref(),
                        "set_led_breathe",
                        frames::cmd_set_indicator_breathe(enabled),
                        &emit_pkt,
                        || {
                            update_snap(&snapshot, &on_snapshot, |s| {
                                if let Some(ind) = s.indicator.as_mut() {
                                    ind.breathe_enabled = Some(enabled);
                                }
                            });
                        },
                    );
                    let _ = reply.send(res);
                }
                DriverCommand::SetMicEnable(enabled, reply) => {
                    let res = write_and_refresh(
                        device.as_ref(),
                        "set_mic_enable",
                        frames::cmd_set_mic_enable(enabled),
                        &emit_pkt,
                        || {
                            update_snap(&snapshot, &on_snapshot, |s| {
                                s.mic_enabled = Some(enabled);
                            });
                        },
                    );
                    let _ = reply.send(res);
                }
                DriverCommand::SetMicNr(nr, reply) => {
                    let mut frame = [0u8; 64];
                    frame[0] = 0x01;
                    frame[1] = 0x01;
                    frame[2] = 0x90;
                    frame[3] = 0x04;
                    frame[4] = nr.mic1_low;
                    frame[5] = nr.mic1_high;
                    frame[6] = nr.mic2_low;
                    frame[7] = nr.mic2_high;
                    let nr_clone = nr.clone();
                    let res = write_and_refresh(
                        device.as_ref(),
                        "set_mic_nr",
                        frame,
                        &emit_pkt,
                        || {
                            update_snap(&snapshot, &on_snapshot, |s| {
                                s.mic_nr = Some(nr_clone);
                            });
                        },
                    );
                    let _ = reply.send(res);
                }
                DriverCommand::SetMicUiFlick(enabled, reply) => {
                    let res = write_and_refresh(
                        device.as_ref(),
                        "set_mic_ui_flick",
                        frames::cmd_set_mic_ui_flick(enabled),
                        &emit_pkt,
                        || {
                            update_snap(&snapshot, &on_snapshot, |s| {
                                s.mic_ui_flick = Some(enabled);
                            });
                        },
                    );
                    let _ = reply.send(res);
                }
                DriverCommand::SetOnboardShortcut(index, entries, reply) => {
                    let res = if let Some(d) = device.as_ref() {
                        // Clear fixed function first so shortcut takes effect cleanly
                        let _ = send_raw_frame(
                            d,
                            "clear_fixed_fn",
                            &frames::cmd_set_button_fixed_function(index, 0),
                            &emit_pkt,
                        );
                        thread::sleep(Duration::from_millis(80));
                        let req = frames::cmd_set_onboard_shortcut(index, &entries);
                        let write_res =
                            query_reply(d, "set_onboard_key", req, 0x01, 0x06, 0x50, &emit_pkt);
                        match write_res {
                            Ok(_) => {
                                thread::sleep(Duration::from_millis(60));
                                read_onboard_slot_into_snap(
                                    d,
                                    index,
                                    &snapshot,
                                    &on_snapshot,
                                    &emit_pkt,
                                );
                                Ok(())
                            }
                            Err(e) => Err(e),
                        }
                    } else {
                        Err("AU05 is not connected".into())
                    };
                    let _ = reply.send(res);
                }
            }
        }

        // 3. Connected device housekeeping & input read
        let mut disconnect = false;
        if let Some(d) = device.as_ref() {
            // Check idle pause
            if host_control_enabled
                && host_control_active
                && idle_pause_sec > 0
                && last_activity.elapsed() >= Duration::from_secs(idle_pause_sec as u64)
            {
                engine.release_all_holds();
                let _ = leave_host_online(d, &emit_pkt);
                host_control_active = false;
                idle_paused = true;
                update_snap(&snapshot, &on_snapshot, |s| {
                    s.host_control_active = false;
                    s.idle_paused = true;
                });
            }

            // Heartbeat every 1 second when host control is active
            if host_control_active && last_heartbeat.elapsed() >= Duration::from_secs(1) {
                last_heartbeat = Instant::now();
                if send_raw_frame(d, "heartbeat", &frames::cmd_heartbeat(), &emit_pkt).is_err() {
                    disconnect = true;
                }
            }

            // Periodic online status check (queries dongle only so device can still sleep while idle-paused);
            // battery polling is skipped while idle-paused to avoid waking the device.
            if !disconnect && last_online_poll.elapsed() >= Duration::from_secs(5) {
                last_online_poll = Instant::now();
                match query_reply_raw(
                    d,
                    "poll_online",
                    frames::cmd_dongle_online(),
                    0x06,
                    0x03,
                    0x0A,
                    &emit_pkt,
                ) {
                    Ok(payload) => {
                        let online = payload[0] == 0x01;
                        let prev_online = snapshot.lock().unwrap().device_online;
                        if online != prev_online {
                            if online && idle_paused {
                                // Device woke back up after sleeping/disconnecting: resume automatically
                                idle_paused = false;
                                last_activity = Instant::now();
                            }
                            update_snap(&snapshot, &on_snapshot, |s| {
                                s.device_online = online;
                                if !online {
                                    s.battery = None;
                                } else {
                                    s.idle_paused = idle_paused;
                                }
                            });
                            if online {
                                let _ = refresh_full_state(d, &snapshot, &on_snapshot, &emit_pkt);
                                if snapshot.lock().unwrap().battery.is_some() {
                                    last_battery_poll = Instant::now();
                                }
                                if host_control_enabled && !host_control_active {
                                    if enter_host_online(d, &emit_pkt).is_ok() {
                                        host_control_active = true;
                                        last_heartbeat = Instant::now();
                                        update_snap(&snapshot, &on_snapshot, |s| {
                                            s.host_control_active = true;
                                        });
                                    }
                                }
                            } else {
                                engine.release_all_holds();
                            }
                        }

                        if online && !idle_paused && last_battery_poll.elapsed() >= Duration::from_secs(20) {
                            last_battery_poll = Instant::now();
                            if let Ok(bp) = query_reply(
                                d,
                                "poll_battery",
                                frames::cmd_battery(),
                                0x01,
                                0x01,
                                0x02,
                                &emit_pkt,
                            ) {
                                if let Some(bat) = frames::parse_battery(&bp) {
                                    update_snap(&snapshot, &on_snapshot, |s| {
                                        s.battery = Some(bat);
                                    });
                                }
                            }
                        }
                    }
                    Err(QueryError::Io(_)) => {
                        disconnect = true;
                    }
                    Err(QueryError::Timeout(_)) => {
                        // Ignore occasional timeout
                    }
                }
            }

            // Read incoming HID reports (non-blocking / short 20ms timeout for low latency)
            if !disconnect {
                let mut buf = [0u8; 64];
                match d.read_timeout(&mut buf, 20) {
                    Ok(n) if n > 0 => {
                        let pt = tea::decode_report(&buf[..n]);
                        match frames::parse_frame(&pt) {
                            DecodedFrame::KeyNotice(notice) => {
                                last_activity = Instant::now();
                                emit_pkt(
                                    "RX",
                                    &format!(
                                        "key {:?} {}",
                                        notice.control,
                                        if notice.pressed { "DOWN" } else { "UP" }
                                    ),
                                    &pt[..12],
                                );
                                on_key(notice.clone());
                                if host_control_active {
                                    engine.handle_key_notice(notice);
                                }
                            }
                            DecodedFrame::HeartbeatNotice => {}
                            DecodedFrame::Reply {
                                cmd,
                                grp,
                                opcode,
                                status,
                                ..
                            } => {
                                emit_pkt(
                                    "RX",
                                    &format!("async reply {cmd:02x}/{grp:02x}/{opcode:02x} st={status:02x}"),
                                    &pt[..16],
                                );
                            }
                            DecodedFrame::Unknown(_) => {}
                        }
                    }
                    Ok(_) => {}
                    Err(_) => {
                        disconnect = true;
                    }
                }
            }
        } else {
            thread::sleep(Duration::from_millis(50));
        }

        if disconnect {
            engine.release_all_holds();
            device = None;
            host_control_active = false;
            idle_paused = false;
            update_snap(&snapshot, &on_snapshot, |s| {
                s.dongle_connected = false;
                s.device_online = false;
                s.host_control_active = false;
                s.idle_paused = false;
                s.battery = None;
            });
        }
    }
}

fn update_snap<F>(snapshot: &Arc<Mutex<DeviceSnapshot>>, on_snapshot: &SnapshotCallback, f: F)
where
    F: FnOnce(&mut DeviceSnapshot),
{
    let cloned = {
        let mut guard = snapshot.lock().unwrap();
        f(&mut guard);
        guard.clone()
    };
    on_snapshot(cloned);
}

fn send_raw_frame<F>(
    dev: &HidDevice,
    kind: &str,
    plaintext: &[u8; 64],
    emit_pkt: &F,
) -> Result<(), String>
where
    F: Fn(&str, &str, &[u8]),
{
    if kind != "heartbeat" {
        emit_pkt("TX", kind, &plaintext[..16]);
    }
    let report = tea::encode_report(plaintext);
    dev.write(&report)
        .map(|_| ())
        .map_err(|e| format!("HID write failed ({kind}): {e}"))
}

fn enter_host_online<F>(dev: &HidDevice, emit_pkt: &F) -> Result<(), String>
where
    F: Fn(&str, &str, &[u8]),
{
    send_raw_frame(dev, "software_online", &frames::cmd_software_online(true), emit_pkt)?;
    thread::sleep(Duration::from_millis(30));
    send_raw_frame(dev, "heartbeat_init", &frames::cmd_heartbeat(), emit_pkt)?;
    Ok(())
}

fn leave_host_online<F>(dev: &HidDevice, emit_pkt: &F) -> Result<(), String>
where
    F: Fn(&str, &str, &[u8]),
{
    send_raw_frame(dev, "software_offline", &frames::cmd_software_online(false), emit_pkt)
}

enum QueryError {
    Io(String),
    Timeout(String),
}

impl QueryError {
    fn into_string(self) -> String {
        match self {
            Self::Io(s) | Self::Timeout(s) => s,
        }
    }
}

fn query_reply_raw<F>(
    dev: &HidDevice,
    kind: &str,
    req: [u8; 64],
    expected_cmd: u8,
    expected_grp: u8,
    expected_op: u8,
    emit_pkt: &F,
) -> Result<[u8; 60], QueryError>
where
    F: Fn(&str, &str, &[u8]),
{
    send_raw_frame(dev, kind, &req, emit_pkt).map_err(QueryError::Io)?;
    let deadline = Instant::now() + Duration::from_millis(550);
    let mut buf = [0u8; 64];
    while Instant::now() < deadline {
        let rem = deadline
            .saturating_duration_since(Instant::now())
            .as_millis() as i32;
        if rem <= 0 {
            break;
        }
        match dev.read_timeout(&mut buf, rem.min(80)) {
            Ok(n) if n > 0 => {
                let pt = tea::decode_report(&buf[..n]);
                if let DecodedFrame::Reply {
                    cmd,
                    grp,
                    opcode,
                    payload,
                    ..
                } = frames::parse_frame(&pt)
                {
                    if cmd == expected_cmd && grp == expected_grp && opcode == expected_op {
                        if kind != "poll_online" {
                            emit_pkt("RX", kind, &pt[..20]);
                        }
                        return Ok(payload);
                    }
                }
            }
            Ok(_) => {}
            Err(e) => return Err(QueryError::Io(format!("HID read error ({kind}): {e}"))),
        }
    }
    Err(QueryError::Timeout(format!("Timeout waiting for {kind}")))
}

fn query_reply<F>(
    dev: &HidDevice,
    kind: &str,
    req: [u8; 64],
    expected_cmd: u8,
    expected_grp: u8,
    expected_op: u8,
    emit_pkt: &F,
) -> Result<[u8; 60], String>
where
    F: Fn(&str, &str, &[u8]),
{
    query_reply_raw(
        dev,
        kind,
        req,
        expected_cmd,
        expected_grp,
        expected_op,
        emit_pkt,
    )
    .map_err(QueryError::into_string)
}

fn write_and_refresh<F, U>(
    dev: Option<&HidDevice>,
    kind: &str,
    frame: [u8; 64],
    emit_pkt: &F,
    after: U,
) -> Result<(), String>
where
    F: Fn(&str, &str, &[u8]),
    U: FnOnce(),
{
    let d = dev.ok_or_else(|| "AU05 is not connected".to_string())?;
    send_raw_frame(d, kind, &frame, emit_pkt)?;
    after();
    Ok(())
}

fn current_indicator_record(snapshot: &Arc<Mutex<DeviceSnapshot>>) -> [u8; 24] {
    let s = snapshot.lock().unwrap();
    if let Some(ind) = s.indicator.as_ref() {
        if ind.raw_bytes.len() >= 24 {
            let mut rec = [0u8; 24];
            rec.copy_from_slice(&ind.raw_bytes[..24]);
            return rec;
        }
    }
    frames::DEFAULT_INDICATOR_RECORD
}

fn apply_work_leds_to_device<F>(
    dev: &HidDevice,
    snapshot: &Arc<Mutex<DeviceSnapshot>>,
    on_snapshot: &SnapshotCallback,
    emit_pkt: &F,
    types: [u8; 4],
    force_retrigger: bool,
    single_focus: Option<u8>,
) -> Result<(), String>
where
    F: Fn(&str, &str, &[u8]),
{
    let has_cached = snapshot
        .lock()
        .unwrap()
        .indicator
        .as_ref()
        .is_some_and(|i| i.raw_bytes.len() >= 24);
    if !has_cached {
        read_indicator_into_snap(dev, snapshot, on_snapshot, emit_pkt);
    }

    let mut rec = current_indicator_record(snapshot);
    let mut wrote_any = false;

    // 1. Ensure Work Mode (mode = 2) using single-bit mask 0x01
    if rec[2] != 2 {
        rec[2] = 2;
        send_raw_frame(
            dev,
            "led_mode_work",
            &frames::cmd_write_indicator(&rec, frames::LED_MASK_MODE, 0),
            emit_pkt,
        )?;
        thread::sleep(Duration::from_millis(25));
        wrote_any = true;
    }

    // 2. Write each changed (or re-triggered) LED with single-bit masks
    for idx in 0..4usize {
        let base = 4 + 5 * idx;
        let prev_type = rec[base];
        let next_type = types[idx].min(2);

        if let Some(f) = single_focus {
            if idx != (f.min(3) as usize) && prev_type == next_type {
                continue;
            }
        }

        // Ensure visible brightness (0..=20 scale; restore if previously clobbered too low)
        if next_type == 2 && rec[base + 3] < 10 {
            rec[base + 3] = 15;
            send_raw_frame(
                dev,
                &format!("led{idx}_breathe_bright"),
                &frames::cmd_write_indicator(&rec, frames::LED_MASK_BREATHE_BRIGHTNESS, idx as u8),
                emit_pkt,
            )?;
            thread::sleep(Duration::from_millis(20));
            wrote_any = true;
        }
        if next_type == 1 && rec[base + 4] < 10 {
            rec[base + 4] = 15;
            send_raw_frame(
                dev,
                &format!("led{idx}_solid_bright"),
                &frames::cmd_write_indicator(
                    &rec,
                    frames::LED_MASK_ALWAYS_ON_BRIGHTNESS,
                    idx as u8,
                ),
                emit_pkt,
            )?;
            thread::sleep(Duration::from_millis(20));
            wrote_any = true;
        }

        let need_type_write = prev_type != next_type
            || (force_retrigger && next_type != 0)
            || single_focus == Some(idx as u8);
        if need_type_write {
            rec[base] = next_type;
            send_raw_frame(
                dev,
                &format!("led{idx}_type_{next_type}"),
                &frames::cmd_write_indicator(&rec, frames::LED_MASK_TYPE, idx as u8),
                emit_pkt,
            )?;
            thread::sleep(Duration::from_millis(20));
            wrote_any = true;
        }
    }

    if wrote_any {
        let led_types = [rec[4], rec[9], rec[14], rec[19]];
        let all_on_brightness = rec[3];
        let raw_bytes = rec.to_vec();
        update_snap(snapshot, on_snapshot, |s| {
            let prev_breathe = s.indicator.as_ref().and_then(|i| i.breathe_enabled);
            s.indicator = Some(IndicatorSettings {
                mode: 2,
                all_on_brightness,
                led_types,
                breathe_enabled: prev_breathe,
                raw_bytes,
            });
        });
    }

    Ok(())
}

fn read_indicator_into_snap<F>(
    dev: &HidDevice,
    snapshot: &Arc<Mutex<DeviceSnapshot>>,
    on_snapshot: &SnapshotCallback,
    emit_pkt: &F,
) where
    F: Fn(&str, &str, &[u8]),
{
    let raw = query_reply(
        dev,
        "get_indicator",
        frames::cmd_get_indicator_all(),
        0x01,
        0x0B,
        0x88,
        emit_pkt,
    )
    .ok();
    let breathe = query_reply(
        dev,
        "get_breathe",
        frames::cmd_get_indicator_breathe(),
        0x01,
        0x01,
        0x43,
        emit_pkt,
    )
    .ok()
    .map(|p| p[0] != 0);

    if let Some(p) = raw {
        let mode = p[2];
        let all_on_brightness = p[3];
        let led_types = [p[4], p[9], p[14], p[19]];
        update_snap(snapshot, on_snapshot, |s| {
            s.indicator = Some(IndicatorSettings {
                mode,
                all_on_brightness,
                led_types,
                breathe_enabled: breathe,
                raw_bytes: p[..24].to_vec(),
            });
        });
    }
}

fn read_onboard_slot_into_snap<F>(
    dev: &HidDevice,
    idx: u8,
    snapshot: &Arc<Mutex<DeviceSnapshot>>,
    on_snapshot: &SnapshotCallback,
    emit_pkt: &F,
) where
    F: Fn(&str, &str, &[u8]),
{
    if let Ok(p) = query_reply(
        dev,
        &format!("get_key_{idx}"),
        frames::cmd_get_onboard_shortcut(idx),
        0x01,
        0x06,
        0x50,
        emit_pkt,
    ) {
        let entries = frames::parse_onboard_shortcut(&p);
        let display = format_onboard_entries(&entries);
        if let Some(control) = ControlId::from_index(idx) {
            update_snap(snapshot, on_snapshot, |s| {
                if let Some(slot) = s.onboard_keys.iter_mut().find(|k| k.index == idx) {
                    slot.entries = entries;
                    slot.display = display;
                } else {
                    s.onboard_keys.push(OnboardSlotInfo {
                        index: idx,
                        control,
                        entries,
                        display,
                    });
                }
            });
        }
    }
}

fn refresh_full_state<F>(
    dev: &HidDevice,
    snapshot: &Arc<Mutex<DeviceSnapshot>>,
    on_snapshot: &SnapshotCallback,
    emit_pkt: &F,
) -> Result<(), String>
where
    F: Fn(&str, &str, &[u8]),
{
    let online = query_reply(
        dev,
        "dongle_online",
        frames::cmd_dongle_online(),
        0x06,
        0x03,
        0x0A,
        emit_pkt,
    )
    .map(|p| p[0] == 0x01)
    .unwrap_or(false);

    let dongle_ver = query_reply(
        dev,
        "dongle_ver",
        frames::cmd_dongle_version(),
        0x06,
        0x02,
        0x03,
        emit_pkt,
    )
    .ok()
    .and_then(|p| frames::parse_version(&p));

    update_snap(snapshot, on_snapshot, |s| {
        s.device_online = online;
        if !online {
            s.battery = None;
        }
        if dongle_ver.is_some() {
            s.dongle_version = dongle_ver;
        }
    });

    if !online {
        return Ok(());
    }

    let device_ver = query_reply(
        dev,
        "device_ver",
        frames::cmd_device_version(),
        0x01,
        0x04,
        0x04,
        emit_pkt,
    )
    .ok()
    .and_then(|p| frames::parse_version(&p));

    let battery = query_reply(
        dev,
        "battery",
        frames::cmd_battery(),
        0x01,
        0x01,
        0x02,
        emit_pkt,
    )
    .ok()
    .and_then(|p| frames::parse_battery(&p));

    let standby = query_reply(
        dev,
        "standby_time",
        frames::cmd_get_standby_time(),
        0x01,
        0x01,
        0x2C,
        emit_pkt,
    )
    .ok()
    .and_then(|p| frames::parse_u32_le(&p));

    let sleep = query_reply(
        dev,
        "sleep_time",
        frames::cmd_get_sleep_time(),
        0x01,
        0x01,
        0x42,
        emit_pkt,
    )
    .ok()
    .and_then(|p| frames::parse_u32_le(&p));

    let mic_enable = query_reply(
        dev,
        "mic_enable",
        frames::cmd_get_mic_enable(),
        0x01,
        0x01,
        0x2A,
        emit_pkt,
    )
    .ok()
    .map(|p| p[0] != 0);

    let mic_nr = query_reply(
        dev,
        "mic_nr",
        frames::cmd_get_mic_nr(),
        0x01,
        0x01,
        0x90,
        emit_pkt,
    )
    .ok()
    .map(|p| MicNrSettings {
        mic1_low: p[0],
        mic1_high: p[1],
        mic2_low: p[2],
        mic2_high: p[3],
    });

    let mic_ui_flick = query_reply(
        dev,
        "mic_ui_flick",
        frames::cmd_get_mic_ui_flick(),
        0x01,
        0x06,
        0x24,
        emit_pkt,
    )
    .ok()
    .map(|p| p[0] != 0);

    update_snap(snapshot, on_snapshot, |s| {
        s.device_version = device_ver;
        if battery.is_some() {
            s.battery = battery;
        }
        s.standby_seconds = standby;
        s.sleep_seconds = sleep;
        s.mic_enabled = mic_enable;
        s.mic_nr = mic_nr;
        s.mic_ui_flick = mic_ui_flick;
        s.onboard_keys.clear();
    });

    read_indicator_into_snap(dev, snapshot, on_snapshot, emit_pkt);

    for idx in 0..6u8 {
        read_onboard_slot_into_snap(dev, idx, snapshot, on_snapshot, emit_pkt);
    }

    Ok(())
}
