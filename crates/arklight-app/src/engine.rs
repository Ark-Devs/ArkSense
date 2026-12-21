//! The lighting engine: one background thread that owns every device, renders
//! the scene at the configured frame rate and sends it out.
//!
//! The UI never touches hardware. It sends a whole new [`Config`] when the user
//! changes something, and reads [`Shared`] to draw previews and status.

use crate::audio::AudioLevels;
use crate::fans::FanShared;
use arklight_core::game::GameLive;
use arklight_core::config::{Config, ExitBehavior, ZoneSettings};
use arklight_core::effect::{EffectKind, Inputs};
use arklight_core::hardware::{self, HwLighting};
use arklight_core::Rgb;
use arklight_devices::keyboard::{KbLighting, KeyboardOps, Macro, SwitchField};
use arklight_devices::{Control, DeviceKind, LightDevice};
use serde::Serialize;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// `--demo`: pretend devices instead of real ones.
pub static DEMO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A request from the Keyboard page, answered on its own channel.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum KbReq {
    Info,
    SetProfile { profile: u8 },
    Keymap,
    SetKeys { keys: Vec<(u8, [u8; 4])> },
    Switches,
    WriteSwitches { field: SwitchField, keys: Vec<(u8, u16)> },
    RapidTrigger { keys: Vec<u8>, on: bool },
    ReadMacro { slot: u8 },
    WriteMacro { slot: u8, r#macro: Macro },
    GetLighting,
    SetLighting { main: KbLighting, side: Option<KbLighting> },
    PerKey { colors: Vec<Rgb> },
}

pub type KbReply = Result<serde_json::Value, String>;

pub enum Cmd {
    Keyboard(KbReq, Sender<KbReply>),
    Config(Box<Config>),
    Rescan,
    /// Flash one zone (or, with a device key, all its zones) so it can be found.
    Identify(String),
    /// Hand devices back and stop. The sender waits on the reply.
    Quit(Sender<()>),
}

#[derive(Debug, Clone, Serialize)]
pub struct ZoneView {
    pub key: String,
    pub name: String,
    pub leds: usize,
    pub resizable: bool,
    pub settings: ZoneSettings,
    /// Last colours sent (or, for keyboards, an approximation).
    pub preview: Vec<Rgb>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeviceView {
    pub key: String,
    pub name: String,
    pub kind: DeviceKind,
    pub control: Control,
    pub detail: String,
    pub zones: Vec<ZoneView>,
    pub error: Option<String>,
    pub has_keyboard_page: bool,
    pub location: Option<String>,
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct Shared {
    pub devices: Vec<DeviceView>,
    /// Problems found while looking for devices.
    pub notes: Vec<String>,
    /// Devices ArkSense looks for that aren't there, with the reason.
    pub missing: Vec<arklight_devices::Missing>,
    pub fps: f32,
    /// Busy time per frame, to prove the engine stays light.
    pub frame_ms: f32,
    pub scanning: bool,
    /// One line on the OpenRGB connection, for Settings.
    pub openrgb: String,
}

pub type SharedState = Arc<Mutex<Shared>>;

struct Live {
    dev: Box<dyn LightDevice>,
    error: Option<String>,
    // Keyboard (hardware control) bookkeeping.
    sent: Option<HwLighting>,
    pending: Option<(HwLighting, Instant)>,
    last_write: Option<Instant>,
    last_kind: Option<EffectKind>,
    // Streaming bookkeeping: what was last sent and when, so a still scene is
    // written once instead of 30 times a second.
    last_frame: Vec<Vec<Rgb>>,
    last_push: Option<Instant>,
}

impl Live {
    fn new(dev: Box<dyn LightDevice>) -> Self {
        Live { dev, error: None, sent: None, pending: None, last_write: None, last_kind: None, last_frame: Vec::new(), last_push: None }
    }
}

pub fn spawn(
    cfg: Config,
    rx: Receiver<Cmd>,
    shared: SharedState,
    audio: Arc<AudioLevels>,
    fans: FanShared,
) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name("arklight-engine".into())
        .spawn(move || run(cfg, rx, shared, audio, fans))
        .expect("engine thread")
}

fn lock(s: &SharedState) -> std::sync::MutexGuard<'_, Shared> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

/// Find devices, apply per-device switches and zone settings.
fn refresh(cfg: &Config, shared: &SharedState) -> (Vec<Live>, Vec<Vec<ZoneSettings>>) {
    let mut devices = discover(cfg, shared);
    for l in devices.iter_mut() {
        l.dev.set_side_light(cfg.keyboard.side_light);
        l.dev.set_side_look(side_look(cfg));
    }
    let settings = zone_settings(cfg, &devices);
    apply_zone_sizes(&mut devices, &settings);
    (devices, settings)
}

fn discover(cfg: &Config, shared: &SharedState) -> Vec<Live> {
    lock(shared).scanning = true;
    let (usb, mut notes, missing) = if DEMO.load(std::sync::atomic::Ordering::Relaxed) {
        (arklight_devices::demo::devices(), Vec::new(), arklight_devices::demo::missing())
    } else {
        let s = arklight_devices::discover_usb(&cfg.drivers);
        (s.found, s.notes, s.missing)
    };
    let mut out: Vec<Live> = usb.into_iter().map(Live::new).collect();
    let openrgb_line = if DEMO.load(std::sync::atomic::Ordering::Relaxed) {
        "Demo mode: OpenRGB isn't contacted.".to_string()
    } else if !cfg.openrgb.enabled {
        "Off.".to_string()
    } else {
        // Leave boards and keyboards ArkSense drives itself to ArkSense, so two
        // programs never write to the same device.
        let has_board = out.iter().any(|l| l.dev.kind() == DeviceKind::Motherboard);
        let has_kb = out.iter().any(|l| l.dev.kind() == DeviceKind::Keyboard);
        let has_nzxt = out.iter().any(|l| l.dev.kind() == DeviceKind::Nzxt);
        let has_mouse = out.iter().any(|l| l.dev.kind() == DeviceKind::Mouse);
        let skip = move |d: &arklight_devices::openrgb::ControllerDesc| {
            (has_board && d.kind == 0)
                || (has_kb && d.kind == 5)
                || (has_mouse && d.kind == 6)
                || (has_nzxt && d.name.to_ascii_lowercase().contains("nzxt"))
        };
        match arklight_devices::openrgb::open_all(&cfg.openrgb.host, cfg.openrgb.port, skip) {
            Ok(v) => {
                let n = v.len();
                out.extend(v.into_iter().map(Live::new));
                if n == 0 {
                    "Connected, but OpenRGB listed no devices ArkSense can use. Open OpenRGB's own window once to see whether it finds your board. Gigabyte RGB Fusion boards and RAM need OpenRGB run as administrator with PawnIO installed; restart ArkSense as admin so the built-in OpenRGB is too.".to_string()
                } else {
                    format!("Connected. {n} device{} added from OpenRGB.", if n == 1 { "" } else { "s" })
                }
            }
            Err(e) => format!(
                "{e:#}. If you installed OpenRGB yourself, open it and press Start Server on its SDK Server tab, or quit it and use the built-in one (Settings, Setup)."
            ),
        }
    };
    // A WLED panel used as a screen (wled-matrix driver) isn't also a light.
    let screens = arklight_devices::drivers::wled_matrix::hosts(cfg.drivers.get("wled-matrix").unwrap_or(&serde_json::Value::Null));
    for w in cfg.wled.iter().filter(|w| w.enabled && !w.host.trim().is_empty() && !screens.contains(&w.host.trim().to_string())) {
        match arklight_devices::wled::Wled::connect(w.host.trim(), &w.name) {
            Ok(d) => out.push(Live::new(Box::new(d))),
            Err(e) => notes.push(format!("{}: {e:#}", w.host)),
        }
    }
    let mut s = lock(shared);
    s.notes = notes;
    s.missing = missing;
    s.openrgb = openrgb_line;
    s.scanning = false;
    out
}

/// Zone settings, filling in an even left-to-right layout for zones the user
/// hasn't placed yet.
fn zone_settings(cfg: &Config, devices: &[Live]) -> Vec<Vec<ZoneSettings>> {
    let streamed: usize = devices
        .iter()
        .filter(|l| l.dev.control() == Control::Stream)
        .map(|l| l.dev.zones().len())
        .sum::<usize>()
        .max(1);
    let mut idx = 0usize;
    devices
        .iter()
        .map(|l| {
            l.dev
                .zones()
                .iter()
                .map(|z| {
                    let auto_start = idx as f32 / streamed as f32;
                    if l.dev.control() == Control::Stream {
                        idx += 1;
                    }
                    let mut s = cfg.zones.get(&z.key).cloned().unwrap_or(ZoneSettings {
                        leds: z.leds,
                        start: auto_start,
                        span: 1.0 / streamed as f32,
                        ..Default::default()
                    });
                    fit_on_line(&mut s);
                    s
                })
                .collect()
        })
        .collect()
}

/// Keeps a zone inside the sync line: an older layout could leave one starting
/// past the end, which showed as a chip hanging off the right edge.
fn fit_on_line(s: &mut ZoneSettings) {
    if !s.span.is_finite() || s.span <= 0.0 {
        s.span = 0.1;
    }
    s.span = s.span.clamp(0.02, 1.0);
    if !s.start.is_finite() {
        s.start = 0.0;
    }
    s.start = s.start.clamp(0.0, 1.0 - s.span);
}

fn apply_zone_sizes(devices: &mut [Live], settings: &[Vec<ZoneSettings>]) {
    for (l, zs) in devices.iter_mut().zip(settings) {
        let zones = l.dev.zones();
        for (i, (z, s)) in zones.iter().zip(zs).enumerate() {
            if z.resizable && s.leds != z.leds && s.leds > 0 {
                l.dev.set_zone_leds(i, s.leds);
            }
        }
    }
}

fn run(mut cfg: Config, rx: Receiver<Cmd>, shared: SharedState, audio: Arc<AudioLevels>, fans: FanShared) {
    let start = Instant::now();
    let (mut devices, mut settings) = refresh(&cfg, &shared);
    let mut last_retry = Instant::now();
    let mut fps_count = 0u32;
    let mut fps_since = Instant::now();
    let mut busy_acc = Duration::ZERO;
    let mut frames: Vec<Vec<Vec<Rgb>>> = Vec::new();
    let mut identify: Option<(String, Instant)> = None;

    loop {
        let frame_start = Instant::now();
        if identify.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(3)) {
            identify = None;
        }

        // ---- live inputs ----
        audio.set_wanted(cfg.effect.kind.uses_audio());
        let (level, bass) = audio.get();
        let inp = Inputs {
            t: start.elapsed().as_secs_f32(),
            audio_level: level,
            audio_bass: bass,
            cpu_temp_c: crate::fans::cpu_temp(&fans),
        };

        // ---- render + send ----
        // Game mode takes over every light while a CS2 match is on.
        let game = if cfg.game.enabled { crate::game::current() } else { None };
        let game_t = crate::game::now();
        frames.resize_with(devices.len(), Vec::new);
        for (di, l) in devices.iter_mut().enumerate() {
            let zones = l.dev.zones();
            let zs = &settings[di];
            let frame = &mut frames[di];
            frame.resize_with(zones.len(), Vec::new);
            for (zi, z) in zones.iter().enumerate() {
                let s = &zs[zi];
                let buf = &mut frame[zi];
                let n = if l.dev.control() == Control::Stream { z.leds } else { 12 };
                buf.resize(n, Rgb::BLACK);
                if s.enabled {
                    match &game {
                        Some(g) => {
                            let n = buf.len().max(1) as f32;
                            for (i, px) in buf.iter_mut().enumerate() {
                                let f = (i as f32 + 0.5) / n;
                                let pos = s.start + s.span * if s.reverse { 1.0 - f } else { f };
                                *px = arklight_core::game::sample(g, &cfg.game.colors, game_t, pos).scale(cfg.effect.brightness);
                            }
                        }
                        None => cfg.effect.render_span(&inp, s.start, s.span, s.reverse, buf),
                    }
                } else {
                    buf.fill(Rgb::BLACK);
                }
                if let Some((key, since)) = &identify {
                    if z.key == *key || z.key.starts_with(&format!("{key}:")) || l.dev.key() == *key {
                        // Four white flashes a second for three seconds.
                        let on = (since.elapsed().as_millis() / 125) % 2 == 0;
                        buf.fill(if on { Rgb::WHITE } else { Rgb::BLACK });
                    }
                }
            }
            if l.error.is_some() {
                continue;
            }
            let res = match l.dev.control() {
                Control::Stream => {
                    let due = match (l.dev.keepalive(), l.last_push) {
                        (Some(k), Some(t)) => t.elapsed() >= k,
                        _ => false,
                    };
                    if l.last_push.is_none() || due || l.last_frame != *frame {
                        let r = l.dev.push_frame(frame);
                        if r.is_ok() {
                            l.last_frame.clone_from(frame);
                            l.last_push = Some(Instant::now());
                        }
                        r
                    } else {
                        Ok(())
                    }
                }
                Control::Hardware => drive_hardware(l, &cfg, &inp),
            };
            if let Err(e) = res {
                log::warn!("{}: {e:#}", l.dev.name());
                l.error = Some(format!("{e:#}"));
            }
        }

        // ---- publish ----
        busy_acc += frame_start.elapsed();
        fps_count += 1;
        let kb_flags: Vec<bool> = devices.iter_mut().map(|l| l.dev.keyboard().is_some()).collect();
        {
            let mut s = lock(&shared);
            s.devices = devices
                .iter()
                .enumerate()
                .map(|(di, l)| DeviceView {
                    key: l.dev.key(),
                    name: l.dev.name(),
                    kind: l.dev.kind(),
                    control: l.dev.control(),
                    detail: l.dev.detail(),
                    location: l.dev.location(),
                    error: l.error.clone(),
                    has_keyboard_page: kb_flags[di],
                    zones: l
                        .dev
                        .zones()
                        .into_iter()
                        .enumerate()
                        .map(|(zi, z)| ZoneView {
                            key: z.key,
                            name: z.name,
                            leds: z.leds,
                            resizable: z.resizable,
                            settings: settings[di][zi].clone(),
                            preview: frames[di].get(zi).cloned().unwrap_or_default(),
                        })
                        .collect(),
                })
                .collect();
            if fps_since.elapsed() >= Duration::from_secs(1) {
                let secs = fps_since.elapsed().as_secs_f32();
                s.fps = fps_count as f32 / secs;
                s.frame_ms = busy_acc.as_secs_f32() * 1000.0 / fps_count.max(1) as f32;
                fps_count = 0;
                busy_acc = Duration::ZERO;
                fps_since = Instant::now();
            }
        }

        // Devices that failed (unplugged, WLED rebooting): look again every 10 s.
        // Only the failed ones are replaced: working devices are left exactly as they
        // are, so a retry never makes the other lights blink.
        if devices.iter().any(|l| l.error.is_some()) && last_retry.elapsed() > Duration::from_secs(10) {
            last_retry = Instant::now();
            retry_failed(&mut devices, &cfg, &shared);
            settings = zone_settings(&cfg, &devices);
            apply_zone_sizes(&mut devices, &settings);
        }

        // ---- wait for the next frame, handling commands meanwhile ----
        let period = Duration::from_secs_f32(1.0 / cfg.fps_clamped() as f32);
        let deadline = frame_start + period;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left) {
                Ok(Cmd::Keyboard(req, reply)) => {
                    let idx = devices.iter_mut().position(|l| l.error.is_none() && l.dev.keyboard().is_some());
                    let res = match idx {
                        Some(i) => {
                            let l = &mut devices[i];
                            // A manual change means the keyboard no longer shows the scene.
                            if matches!(req, KbReq::SetLighting { .. } | KbReq::PerKey { .. }) {
                                l.sent = None;
                            }
                            run_kb(l.dev.keyboard().expect("checked"), req)
                        }
                        None => Err("No keyboard with a settings page is connected. This page is for ROYUAN keyboards like the Attack Shark R85 HE, on the USB cable.".to_string()),
                    };
                    let _ = reply.send(res);
                }
                Ok(Cmd::Config(c)) => {
                    let wled_changed = c.wled != cfg.wled || c.drivers.get("wled-matrix") != cfg.drivers.get("wled-matrix");
                    let orgb_changed = c.openrgb != cfg.openrgb;
                    cfg = *c;
                    // Only the devices whose settings changed are let go and found again.
                    if wled_changed || orgb_changed {
                        devices.retain_mut(|l| {
                            let k = l.dev.kind();
                            let drop = (wled_changed && k == DeviceKind::Network) || (orgb_changed && k == DeviceKind::OpenRgb);
                            if drop && l.error.is_none() {
                                let _ = l.dev.release(cfg.on_exit, cfg.effect.color);
                            }
                            !drop
                        });
                        retry_failed(&mut devices, &cfg, &shared);
                    }
                    for l in devices.iter_mut().filter(|l| l.dev.kind() == DeviceKind::Keyboard) {
                        l.dev.set_side_look(side_look(&cfg));
                        set_side(l, cfg.keyboard.side_light);
                    }
                    settings = zone_settings(&cfg, &devices);
                    apply_zone_sizes(&mut devices, &settings);
                }
                Ok(Cmd::Identify(key)) => {
                    identify = Some((key, Instant::now()));
                }
                Ok(Cmd::Rescan) => {
                    // Add what's new and bring back what failed; leave working lights alone.
                    retry_failed(&mut devices, &cfg, &shared);
                    settings = zone_settings(&cfg, &devices);
                    apply_zone_sizes(&mut devices, &settings);
                }
                Ok(Cmd::Quit(done)) => {
                    release_all(&mut devices, cfg.on_exit, cfg.effect.color.scale(cfg.effect.brightness));
                    let _ = done.send(());
                    return;
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => {
                    release_all(&mut devices, cfg.on_exit, cfg.effect.color);
                    return;
                }
            }
        }
    }
}

fn side_look(cfg: &Config) -> Option<arklight_core::config::LightBar> {
    // Always passed on: while following the keys the bar still needs its
    // speed offset.
    Some(cfg.keyboard.light_bar.clone())
}

fn set_side(l: &mut Live, on: bool) {
    l.dev.set_side_light(on);
    l.sent = None; // send the scene again so the change shows
}

/// Keyboards keep their lighting in the board, so we only write when the
/// wanted built-in effect changes, after the user has stopped dragging sliders
/// (400 ms), and for live effects (temperature) no more often than the
/// configured interval.
fn drive_hardware(l: &mut Live, cfg: &Config, inp: &Inputs) -> anyhow::Result<()> {
    if !cfg.keyboard.enabled {
        return Ok(());
    }
    // In a game the keyboard holds the health colour; hits and shots are too
    // quick for its built-in effects, which take a write per change.
    let want = match cfg.game.enabled.then(crate::game::current).flatten() {
        Some(g) => HwLighting {
            mode: hardware::HwMode::Static,
            color: arklight_core::game::sample(&GameLive { last_hit: None, last_shot: None, flash: 0.0, burning: 0.0, ..g }, &cfg.game.colors, 0.0, 0.5),
            rainbow: false,
            speed: 2,
            brightness: ((cfg.effect.brightness.clamp(0.0, 1.0) * 4.0).round() as u8).max(1),
        },
        None => hardware::equivalent(&cfg.effect, inp),
    };
    let now = Instant::now();
    let scene_changed = l.last_kind != Some(cfg.effect.kind);
    if l.sent == Some(want) {
        l.pending = None;
        return Ok(());
    }
    let live_only = !scene_changed
        && cfg.effect.kind == EffectKind::Temperature
        && l.sent.is_some_and(|s| s.mode == want.mode && s.color.distance(want.color) < 24);
    if live_only {
        return Ok(()); // tiny temperature drift: not worth a write
    }
    match l.pending {
        Some((p, since)) if p == want => {
            let settle = now.duration_since(since) >= Duration::from_millis(400);
            let min_gap = if cfg.effect.kind == EffectKind::Temperature && !scene_changed {
                Duration::from_millis(cfg.keyboard.min_write_interval_ms.max(1000))
            } else {
                Duration::from_millis(400)
            };
            let gap_ok = l.last_write.is_none_or(|t| now.duration_since(t) >= min_gap);
            if settle && gap_ok {
                l.dev.apply_hardware(&want)?;
                l.sent = Some(want);
                l.last_write = Some(now);
                l.last_kind = Some(cfg.effect.kind);
                l.pending = None;
            }
        }
        _ => l.pending = Some((want, now)),
    }
    Ok(())
}

fn retry_failed(devices: &mut Vec<Live>, cfg: &Config, shared: &SharedState) {
    for fresh in discover(cfg, shared) {
        let key = fresh.dev.key();
        match devices.iter().position(|l| l.dev.key() == key) {
            // Still working: keep the one we have; the new handle just closes.
            Some(i) if devices[i].error.is_none() => {}
            Some(i) => {
                log::info!("{}: back", fresh.dev.name());
                let mut f = fresh;
                f.dev.set_side_light(cfg.keyboard.side_light);
                f.dev.set_side_look(side_look(cfg));
                devices[i] = f;
            }
            None => {
                let mut f = fresh;
                f.dev.set_side_light(cfg.keyboard.side_light);
                f.dev.set_side_look(side_look(cfg));
                devices.push(f);
            }
        }
    }
}

fn release_all(devices: &mut [Live], how: ExitBehavior, color: Rgb) {
    for l in devices.iter_mut() {
        if l.error.is_none() {
            if let Err(e) = l.dev.release(how, color) {
                log::warn!("{}: release: {e:#}", l.dev.name());
            }
        }
    }
}

fn run_kb(kb: &mut dyn KeyboardOps, req: KbReq) -> KbReply {
    use serde_json::{json, to_value};
    let r: anyhow::Result<serde_json::Value> = (|| {
        Ok(match req {
            KbReq::Info => to_value(kb.info()?)?,
            KbReq::SetProfile { profile } => {
                kb.set_profile(profile)?;
                json!(true)
            }
            KbReq::Keymap => to_value(kb.read_keymap()?)?,
            KbReq::SetKeys { keys } => {
                kb.set_keys(&keys)?;
                json!(true)
            }
            KbReq::Switches => to_value(kb.read_switches()?)?,
            KbReq::WriteSwitches { field, keys } => {
                kb.write_switches(field, &keys)?;
                json!(true)
            }
            KbReq::RapidTrigger { keys, on } => {
                kb.set_rapid_trigger(&keys, on)?;
                json!(true)
            }
            KbReq::ReadMacro { slot } => to_value(kb.read_macro(slot)?)?,
            KbReq::WriteMacro { slot, r#macro } => {
                kb.write_macro(slot, &r#macro)?;
                json!(true)
            }
            KbReq::GetLighting => {
                let (m, s) = kb.get_lighting()?;
                json!({ "main": m, "side": s })
            }
            KbReq::SetLighting { main, side } => {
                kb.set_lighting(main, side)?;
                json!(true)
            }
            KbReq::PerKey { colors } => {
                kb.upload_per_key(&colors)?;
                json!(true)
            }
        })
    })();
    r.map_err(|e| format!("{e:#}"))
}
