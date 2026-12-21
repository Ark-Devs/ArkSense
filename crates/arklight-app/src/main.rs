#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! ArkSense: one light and fan app for the whole PC.
//!
//! Rust does all the work (engine, drivers, fans, music input). The window is a
//! small web UI in the system WebView, talking to Rust through the commands
//! below. Closing the window hides it to the tray; lights keep running.

mod audio;
mod displays;
mod engine;
mod fans;
mod game;
mod imports;
mod logger;
mod mousebind;
mod platform;
mod scan;
mod sensors;
mod setup;
mod updates;
mod watch;
mod winsensors;

use arklight_core::config::{config_path, Config};
use engine::{Cmd, KbReply, KbReq, SharedState};
use fans::FanShared;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{Manager, RunEvent, WindowEvent};

struct AppState {
    tx: Mutex<Sender<Cmd>>,
    shared: SharedState,
    fans: FanShared,
    audio: Arc<audio::AudioLevels>,
    cfg: Mutex<Config>,
    elevated: bool,
    demo: bool,
    shut: AtomicBool,
    fans_started: bool,
    sensors: sensors::Hub,
    /// Bumped when ArkSense changes the settings itself (a profile switch), so the
    /// window knows to reload them.
    cfg_rev: std::sync::atomic::AtomicU64,
    active_profile: Mutex<String>,
    alerts: Mutex<Vec<(u64, String)>>,
    /// Other lighting programs running now.
    conflicts: Mutex<Vec<String>>,
    /// The OpenRGB ArkSense started, if it started one.
    openrgb: Arc<Mutex<Option<setup::Running>>>,
    /// Progress of a component install, for the Setup card.
    setup_msg: Arc<Mutex<String>>,
    /// Screens (pump LCDs, board OLEDs, LED matrices).
    displays: displays::Hub,
    started: std::time::Instant,
}

impl AppState {
    /// Put a saved profile's lighting and fan curves on.
    fn apply_profile(&self, name: &str) -> Result<(), String> {
        let cfg = {
            let mut g = self.cfg.lock().unwrap_or_else(|e| e.into_inner());
            let p = g.profiles.iter().find(|p| p.name == name).cloned().ok_or_else(|| format!("No profile called {name}"))?;
            g.effect = p.effect.clone();
            if let Some(fc) = p.fan_control {
                g.fan_control = fc;
            }
            g.clone()
        };
        fans::set_control(&self.fans, &cfg.fan_control);
        self.send(Cmd::Config(Box::new(cfg.clone())));
        *self.displays.cfg.lock().unwrap_or_else(|e| e.into_inner()) = Some(cfg.clone());
        let _ = cfg.save(&config_path());
        *self.active_profile.lock().unwrap_or_else(|e| e.into_inner()) = name.to_string();
        self.cfg_rev.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn push_alert(&self, text: String) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let mut g = self.alerts.lock().unwrap_or_else(|e| e.into_inner());
        g.push((now, text));
        let n = g.len();
        if n > 20 {
            g.drain(0..n - 20);
        }
    }

    fn send(&self, c: Cmd) {
        let _ = self.tx.lock().unwrap_or_else(|e| e.into_inner()).send(c);
    }

    /// Hand devices back (as set in Settings) and stop fans. Safe to call twice.
    fn shutdown(&self) {
        if self.shut.swap(true, Ordering::SeqCst) {
            return;
        }
        let cfg = self.cfg.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let _ = cfg.save(&config_path());
        self.sensors.stop_log();
        self.sensors.stop.store(true, Ordering::SeqCst);
        let (done_tx, done_rx) = mpsc::channel();
        self.send(Cmd::Quit(done_tx));
        let _ = done_rx.recv_timeout(Duration::from_secs(4));
        self.displays.stop.store(true, Ordering::SeqCst);
        for _ in 0..20 {
            if self.displays.stopped.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        // Stop the built-in OpenRGB after ArkSense has let go of its devices.
        self.openrgb.lock().unwrap_or_else(|e| e.into_inner()).take();
        self.fans.stop.store(true, Ordering::SeqCst);
        self.fans.interrupt.store(true, Ordering::SeqCst);
        // Wait for the fan thread to hand the fans back to the BIOS (fanctl's loop
        // checks the stop flag about once a second).
        for _ in 0..40 {
            if self.fans.released.load(Ordering::SeqCst) || !self.fans_started {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        log::info!("ArkSense stopped");
    }
}

/// After an update, drop WebView2's cached copy of the window's files, so the
/// new version's pages show instead of the last version's (0.7.0 could show
/// 0.6.4's window). Only the caches go; settings and saved data stay.
fn clear_webview_cache_after_update() {
    let marker = arklight_core::config::data_dir().join("last_version.txt");
    let now = env!("CARGO_PKG_VERSION");
    if std::fs::read_to_string(&marker).map(|v| v.trim() == now).unwrap_or(false) {
        return;
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let profile = std::path::PathBuf::from(local).join("dev.arkdevs.arksense").join("EBWebView").join("Default");
        for d in ["Cache", "Code Cache", "GPUCache", "Service Worker"] {
            let p = profile.join(d);
            if p.exists() {
                match std::fs::remove_dir_all(&p) {
                    Ok(_) => log::info!("cleared {}", p.display()),
                    Err(e) => log::warn!("couldn't clear {}: {e}", p.display()),
                }
            }
        }
    }
    let _ = std::fs::create_dir_all(arklight_core::config::data_dir());
    let _ = std::fs::write(&marker, now);
}

/// Start the OpenRGB ArkSense downloaded, unless one is already serving on the
/// port (the user's own OpenRGB) or it's turned off. Then look for devices
/// again while OpenRGB finishes its own scan.
fn start_builtin_openrgb(st: &AppState) {
    let cfg = st.cfg.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if !cfg.openrgb.enabled || !cfg.openrgb.builtin {
        return;
    }
    let Some(exe) = setup::openrgb_exe() else { return };
    let added = setup::add_smbus_modules(&exe);
    if !added.is_empty() {
        log::info!("copied {} into OpenRGB's folder", added.join(", "));
    }
    if !fanctl_hw::is_elevated() {
        log::warn!("ArkSense isn't running as admin, so OpenRGB can't reach RAM over SMBus");
    }
    if setup::openrgb_listening(cfg.openrgb.port) {
        log::info!("an OpenRGB server is already running; using it");
        return;
    }
    match setup::start_openrgb(&exe, cfg.openrgb.port) {
        Ok(r) => {
            log::info!("started the built-in OpenRGB");
            *st.openrgb.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
        }
        Err(e) => log::warn!("built-in OpenRGB: {e:#}"),
    }
}

/// Watches OpenRGB's device count, ours or the user's, and looks for devices
/// again whenever it changes. OpenRGB finds USB devices in seconds but RAM
/// over SMBus can take a minute, and a device list read too early misses it.
fn watch_openrgb(st: &AppState) {
    let tx = st.tx.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let cfg = st.cfg.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let (host, port) = (cfg.openrgb.host.clone(), cfg.openrgb.port);
    std::thread::Builder::new()
        .name("arksense-openrgb-watch".into())
        .spawn(move || {
            let started = std::time::Instant::now();
            let mut last: Option<u32> = None;
            loop {
                let fast = started.elapsed() < Duration::from_secs(180);
                std::thread::sleep(Duration::from_secs(if fast { 5 } else { 30 }));
                let n = arklight_devices::openrgb::Conn::connect(&host, port).and_then(|mut c| c.count()).ok();
                if n.is_some() && n != last {
                    log::info!("OpenRGB now lists {} devices", n.unwrap_or(0));
                    last = n;
                    if tx.send(Cmd::Rescan).is_err() {
                        return;
                    }
                }
            }
        })
        .ok();
}

// ---------------------------------------------------------------- commands

#[tauri::command(async)]
fn setup_status(st: tauri::State<'_, AppState>) -> serde_json::Value {
    let s = if st.demo {
        setup::Status {
            pawnio: setup::Driver::Installed,
            pawnio_setup_bundled: true,
            modules: true,
            openrgb_installed: true,
            openrgb_running: true,
            openrgb_version: setup::OPENRGB_VERSION,
            elevated: true,
        }
    } else {
        setup::status()
    };
    let builtin_running = st.openrgb.lock().map(|g| g.is_some()).unwrap_or(false);
    json!({ "status": s, "builtin_running": builtin_running, "message": st.setup_msg.lock().map(|m| m.clone()).unwrap_or_default() })
}

/// Install PawnIO or download OpenRGB. Runs on its own thread; the Setup card
/// polls setup_status for progress.
#[tauri::command(async)]
fn setup_install(st: tauri::State<'_, AppState>, component: String) -> Result<String, String> {
    if st.demo {
        return Ok("Demo mode: nothing is installed.".into());
    }
    let msg = st.setup_msg.clone();
    let say = move |m: &str| *msg.lock().unwrap_or_else(|e| e.into_inner()) = m.to_string();
    match component.as_str() {
        "pawnio" => {
            say("Installing PawnIO. Windows will ask for admin rights.");
            let r = setup::install_pawnio().map_err(|e| format!("{e:#}")).and_then(setup::pawnio_result);
            say(match &r {
                Ok(m) => m,
                Err(m) => m,
            });
            r.map(|m| format!("{m} Restart ArkSense as admin to start fan control and the board sensors."))
        }
        "openrgb" => {
            let r = setup::install_openrgb(&say).map_err(|e| format!("{e:#}"));
            match r {
                Ok(_) => {
                    start_builtin_openrgb(&st);
                    Ok("OpenRGB is installed and running in the background. Its devices show up within about 20 seconds.".into())
                }
                Err(e) => {
                    say(&e);
                    Err(e)
                }
            }
        }
        other => Err(format!("Unknown component {other}")),
    }
}

#[tauri::command(async)]
fn reveal_openrgb_logs() {
    let dir = setup::openrgb_log_dir();
    let _ = std::fs::create_dir_all(&dir);
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
}

/// Screens, the drivers built in, and what each screen shows.
#[tauri::command(async)]
fn displays_state(st: tauri::State<'_, AppState>) -> serde_json::Value {
    let screens = st.displays.screens.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let notes = st.displays.notes.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let cfg = st.cfg.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let settings: serde_json::Map<String, serde_json::Value> = screens
        .iter()
        .map(|s| (s.key.clone(), json!(displays::settings_for(&cfg, &s.key, &s.info))))
        .collect();
    let drivers: Vec<serde_json::Value> = arklight_devices::REGISTRY
        .iter()
        .map(|d| {
            json!({
                "id": d.id, "name": d.name, "description": d.description, "status": d.status,
                "tested_on": d.tested_on, "stub_reason": d.stub_reason, "provides": d.provides,
            })
        })
        .collect();
    json!({ "screens": screens, "notes": notes, "settings": settings, "drivers": drivers })
}

/// The picture a screen shows now, as base64 RGB, for the Displays page.
#[tauri::command(async)]
fn display_preview(st: tauri::State<'_, AppState>, key: String) -> Option<serde_json::Value> {
    let info = st.displays.screens.lock().ok()?.iter().find(|s| s.key == key)?.info.clone();
    let cfg = st.cfg.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let t = st.started.elapsed().as_secs_f32();
    let f = displays::preview(&cfg, &key, &info, t, &st.sensors, &st.fans, &st.audio, 240);
    Some(json!({ "w": f.width, "h": f.height, "rgb": displays::base64(&f.rgb_bytes()) }))
}

/// Every ASUS USB device with its report descriptor, for adding a LiveDash
/// driver. Reads only.
#[tauri::command(async)]
fn asus_usb_report(st: tauri::State<'_, AppState>) -> String {
    if st.demo {
        return "Demo mode: no USB devices are read.".into();
    }
    match arklight_devices::hidapi::HidApi::new() {
        Ok(api) => arklight_devices::drivers::asus_livedash::asus_usb_report(&api),
        Err(e) => format!("USB device list unavailable: {e}"),
    }
}

#[tauri::command]
fn displays_rescan(st: tauri::State<'_, AppState>) {
    st.displays.rescan.store(true, Ordering::SeqCst);
}

#[tauri::command(async)]
fn hardware_scan(st: tauri::State<'_, AppState>) -> Vec<scan::Found> {
    let shared = st.shared.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if st.demo {
        return scan::demo();
    }
    let openrgb_running = setup::openrgb_listening(st.cfg.lock().map(|c| c.openrgb.port).unwrap_or(6742));
    scan::scan(&shared.devices, openrgb_running)
}

#[tauri::command(async)]
fn state(st: tauri::State<'_, AppState>) -> serde_json::Value {
    let shared = st.shared.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let fans = st.fans.view.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let (level, bass) = st.audio.get();
    json!({
        "engine": shared,
        "fans": fans,
        "fan_source": st.fans.source.lock().map(|s| s.clone()).unwrap_or_default(),
        "cfg_rev": st.cfg_rev.load(Ordering::SeqCst),
        "active_profile": st.active_profile.lock().map(|s| s.clone()).unwrap_or_default(),
        "alerts": st.alerts.lock().map(|a| a.clone()).unwrap_or_default(),
        "conflicts": st.conflicts.lock().map(|a| a.clone()).unwrap_or_default(),
        "fans_paused": st.fans.pause.load(Ordering::SeqCst),
        "audio": { "level": level, "bass": bass, "failed": st.audio.failed.load(Ordering::Relaxed) },
        "cpu_temp": fans::cpu_temp(&st.fans),
        "elevated": st.elevated,
        "demo": st.demo,
        "version": env!("CARGO_PKG_VERSION"),
        "game": game::view(&st.cfg.lock().map(|c| c.game.colors.clone()).unwrap_or_default()),
    })
}

#[tauri::command(async)]
fn get_config(st: tauri::State<'_, AppState>) -> Config {
    st.cfg.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[tauri::command(async)]
fn set_config(st: tauri::State<'_, AppState>, config: Config) -> Result<(), String> {
    *st.cfg.lock().unwrap_or_else(|e| e.into_inner()) = config.clone();
    fans::set_control(&st.fans, &config.fan_control);
    mousebind::set(&config.mouse.buttons);
    game::set_config(&config.game);
    st.send(Cmd::Config(Box::new(config.clone())));
    *st.displays.cfg.lock().unwrap_or_else(|e| e.into_inner()) = Some(config.clone());
    config.save(&config_path()).map_err(|e| format!("{e:#}"))
}

/// Saves an effect file you picked and returns its id.
#[tauri::command(async)]
fn import_effect(name: String, html: String) -> Result<String, String> {
    imports::import(&name, &html)
}

#[tauri::command(async)]
fn remove_effect(id: String) -> Result<(), String> {
    imports::remove(&id)
}

/// One frame of the imported effect: R, G, B for each column of its canvas.
#[tauri::command]
fn custom_frame(cols: Vec<u8>) {
    imports::set_frame(&cols);
}

/// Writes ArkSense's Game State Integration file into CS2's cfg folder.
#[tauri::command(async)]
fn cs2_setup(st: tauri::State<'_, AppState>) -> Result<String, String> {
    let g = st.cfg.lock().unwrap_or_else(|e| e.into_inner()).game.clone();
    game::setup_cs2(&g)
}

/// Shows a game state for a few seconds: full, half, low, hit, shoot, flash, fire.
#[tauri::command(async)]
fn game_test(kind: String) {
    game::test(&kind);
}

/// Flash a zone or device white for a few seconds so it can be found in the case.
#[tauri::command(async)]
fn identify(st: tauri::State<'_, AppState>, key: String) {
    st.send(Cmd::Identify(key));
}

/// The newest ArkSense on GitHub. Nothing is fetched when checking is turned off.
#[tauri::command(async)]
fn update_check(st: tauri::State<'_, AppState>, force: Option<bool>) -> updates::UpdateInfo {
    let on = st.cfg.lock().map(|c| c.check_updates).unwrap_or(true);
    if !on || st.demo {
        return updates::UpdateInfo { current: env!("CARGO_PKG_VERSION").into(), ..Default::default() };
    }
    updates::check(force.unwrap_or(false))
}

#[tauri::command(async)]
fn open_release(url: String) -> Result<(), String> {
    updates::open_page(&url).map_err(|e| format!("{e:#}"))
}

#[tauri::command(async)]
fn rescan(st: tauri::State<'_, AppState>) {
    st.send(Cmd::Rescan);
}

#[tauri::command(async)]
fn kb(st: tauri::State<'_, AppState>, req: KbReq) -> KbReply {
    let (tx, rx) = mpsc::channel();
    st.send(Cmd::Keyboard(req, tx));
    rx.recv_timeout(Duration::from_secs(30)).map_err(|_| "The keyboard didn't answer in time.".to_string())?
}

/// `ARKLIGHT_PAGE=keyboard/actuation` opens on that page (used for screenshots).
#[tauri::command(async)]
fn initial_page(st: tauri::State<'_, AppState>) -> Option<String> {
    if let Ok(p) = std::env::var("ARKLIGHT_PAGE") {
        return Some(p);
    }
    // First start: show what was found and what drives it.
    let mut cfg = st.cfg.lock().unwrap_or_else(|e| e.into_inner());
    if !cfg.scan_seen && !st.demo {
        cfg.scan_seen = true;
        let _ = cfg.save(&config_path());
        return Some("scan".into());
    }
    None
}

#[tauri::command(async)]
fn kb_layout() -> serde_json::Value {
    json!(arklight_devices::keyboard::layout_75())
}

#[tauri::command(async)]
fn fans_pause(st: tauri::State<'_, AppState>, on: bool) {
    st.fans.pause.store(on, Ordering::SeqCst);
}

#[tauri::command(async)]
fn autostart() -> bool {
    platform::autostart_installed()
}

#[tauri::command(async)]
fn set_autostart(st: tauri::State<'_, AppState>, on: bool) -> Result<String, String> {
    if on {
        platform::install_autostart(st.elevated)
    } else {
        platform::remove_autostart().map(|_| "Removed.".to_string())
    }
}

#[tauri::command(async)]
fn sensors_state(st: tauri::State<'_, AppState>) -> serde_json::Value {
    let h = &st.sensors;
    let readings = h.readings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let hist = h.history.lock().unwrap_or_else(|e| e.into_inner());
    let mm = h.minmax.lock().unwrap_or_else(|e| e.into_inner());
    let list: Vec<serde_json::Value> = readings
        .iter()
        .map(|r| {
            let (lo, hi) = mm.get(&r.id).copied().unwrap_or((r.value, r.value));
            json!({
                "id": r.id, "source": r.source, "device": r.device, "label": r.label,
                "kind": r.kind, "value": r.value, "unit": r.unit, "min": lo, "max": hi,
                "history": hist.get(&r.id).map(|q| q.iter().copied().collect::<Vec<f32>>()).unwrap_or_default(),
            })
        })
        .collect();
    json!({
        "readings": list,
        "sources": *h.sources.lock().unwrap_or_else(|e| e.into_inner()),
        "log": h.log_view(),
        "logs_dir": sensors::logs_dir().display().to_string(),
    })
}

/// Start (with the chosen readings and interval) or stop the CSV log.
#[tauri::command(async)]
fn sensor_log(st: tauri::State<'_, AppState>, start: bool, ids: Vec<String>, interval_s: u32) -> Result<String, String> {
    if start {
        st.sensors.start_log(ids, interval_s)
    } else {
        Ok(st.sensors.stop_log().unwrap_or_default())
    }
}

/// Open the folder the sensor logs go to.
#[tauri::command(async)]
fn reveal_logs() -> Result<(), String> {
    let dir = sensors::logs_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        std::process::Command::new("explorer").arg(&dir).spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command(async)]
fn apply_profile(st: tauri::State<'_, AppState>, name: String) -> Result<(), String> {
    st.apply_profile(&name)
}

/// Program names running now, to pick from when adding one to a profile.
#[tauri::command(async)]
fn running_programs() -> Vec<String> {
    watch::running_programs().into_iter().filter(|p| p.ends_with(".exe") || !cfg!(windows)).collect()
}

#[tauri::command(async)]
fn toggle_overlay(app: tauri::AppHandle) {
    flip_overlay(&app);
}

fn flip_overlay(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("overlay") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            place_overlay(app, &w);
            let _ = w.show();
            let _ = w.set_ignore_cursor_events(true);
        }
    }
}

/// Put the overlay in the chosen corner of the main screen.
fn place_overlay(app: &tauri::AppHandle, w: &tauri::WebviewWindow) {
    let corner = app.state::<AppState>().cfg.lock().map(|c| c.overlay.corner.clone()).unwrap_or_default();
    if let Ok(Some(m)) = w.primary_monitor() {
        let scale = m.scale_factor();
        let (mw, mh) = (m.size().width as f64 / scale, m.size().height as f64 / scale);
        let (ow, oh) = (240.0, 220.0);
        let (x, y) = match corner.as_str() {
            "top-right" => (mw - ow - 16.0, 16.0),
            "bottom-left" => (16.0, mh - oh - 56.0),
            "bottom-right" => (mw - ow - 16.0, mh - oh - 56.0),
            _ => (16.0, 16.0),
        };
        let _ = w.set_position(tauri::LogicalPosition::new(x, y));
    }
}

/// Which supported mouse is plugged in, if any.
#[tauri::command(async)]
fn mouse_find(st: tauri::State<'_, AppState>) -> Option<arklight_devices::sharkmouse::Found> {
    if st.demo {
        return Some(arklight_devices::sharkmouse::Found { name: "Attack Shark R1 (demo)".into(), wired: false, receiver_shared: false });
    }
    let api = arklight_devices::hidapi::HidApi::new().ok()?;
    arklight_devices::sharkmouse::find(&api)
}

/// Send the mouse settings from the config to the R1.
#[tauri::command(async)]
fn mouse_apply(st: tauri::State<'_, AppState>) -> Result<String, String> {
    use arklight_devices::sharkmouse as m;
    let s = st.cfg.lock().map(|c| c.mouse.clone()).unwrap_or_default();
    let dpi = m::dpi_report(s.dpis, s.active_stage, s.angle_snap, s.ripple_control).map_err(|e| e.to_string())?;
    let poll = m::polling_report(s.polling_hz).map_err(|e| e.to_string())?;
    let sleep = m::sleep_report(s.sleep_s, s.deep_sleep_min, s.debounce_ms).map_err(|e| e.to_string())?;
    if st.demo {
        return Ok("Demo mode: nothing was sent.".into());
    }
    let api = arklight_devices::hidapi::HidApi::new().map_err(|e| e.to_string())?;
    m::apply(&api, &[&dpi, &poll, &sleep]).map_err(|e| format!("{e:#}"))?;
    Ok("Sent to the mouse.".into())
}

#[tauri::command(async)]
fn restart_admin(app: tauri::AppHandle, st: tauri::State<'_, AppState>) -> Result<(), String> {
    st.shutdown();
    if platform::relaunch_as_admin() {
        app.exit(0);
        Ok(())
    } else {
        Err("Windows didn't start the admin copy.".into())
    }
}

#[tauri::command(async)]
fn quit(app: tauri::AppHandle, st: tauri::State<'_, AppState>) {
    st.shutdown();
    app.exit(0);
}

// ---------------------------------------------------------------- start-up

fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let minimized_arg = args.iter().any(|a| a == "--minimized");
    let after_elevate = args.iter().any(|a| a == "--after-elevate");
    let demo = args.iter().any(|a| a == "--demo");
    if let Some(i) = args.iter().position(|a| a == "--install-component") {
        logger::init();
        let code = setup::cli(args.get(i + 1).map(String::as_str).unwrap_or(""));
        std::process::exit(code);
    }
    if let Some(i) = args.iter().position(|a| a == "--autostart") {
        let on = args.get(i + 1).map(|v| v == "on").unwrap_or(true);
        // The MSI runs this as SYSTEM, so it names the person installing.
        let user = args.iter().position(|a| a == "--user").and_then(|j| args.get(j + 1)).filter(|u| !u.trim().is_empty());
        let r = if on {
            match user {
                Some(u) => platform::install_autostart_for(u),
                None => platform::install_autostart(fanctl_hw::is_elevated()),
            }
            .map(|_| ())
        } else {
            platform::remove_autostart()
        };
        std::process::exit(if r.is_ok() { 0 } else { 1 });
    }
    if let Some(i) = args.iter().position(|a| a == "--fan-watchdog") {
        logger::init();
        if let Some(pid) = args.get(i + 1).and_then(|p| p.parse().ok()) {
            fans::watchdog_main(pid);
        }
        return;
    }
    engine::DEMO.store(demo, Ordering::Relaxed);
    fans::DEMO.store(demo, Ordering::Relaxed);
    sensors::DEMO.store(demo, Ordering::Relaxed);
    logger::init();

    // One copy at a time: two would fight over the same USB devices. After
    // "Restart as admin" the old copy needs a moment to let go.
    let mut ok = platform::single_instance();
    if !ok && after_elevate {
        for _ in 0..50 {
            std::thread::sleep(Duration::from_millis(100));
            ok = platform::single_instance();
            if ok {
                break;
            }
        }
    }
    if !ok {
        log::info!("already running; exiting");
        return;
    }

    clear_webview_cache_after_update();
    let cfg = Config::load(&config_path()).unwrap_or_else(|e| {
        log::warn!("{e:#}; starting with defaults");
        Config::default()
    });
    log::info!("ArkSense {} starting, config {}", env!("CARGO_PKG_VERSION"), config_path().display());

    let audio = Arc::new(audio::AudioLevels::default());
    audio::spawn(audio.clone());
    let fan_state = fans::new_shared();
    let hub: sensors::Hub = Arc::new(sensors::SensorHub::default());
    *fan_state.sensors.lock().unwrap_or_else(|e| e.into_inner()) = Some(hub.clone());
    *fan_state.control.lock().unwrap_or_else(|e| e.into_inner()) = cfg.fan_control.clone();
    sensors::spawn(hub.clone(), fan_state.clone());
    let fans_started = fans::spawn(fan_state.clone(), cfg.fans_enabled).is_some();
    let shared: SharedState = Arc::new(Mutex::new(engine::Shared::default()));
    let (tx, rx) = mpsc::channel();
    engine::spawn(cfg.clone(), rx, shared.clone(), audio.clone(), fan_state.clone());

    let mut cfg = cfg;
    game::set_config(&cfg.game);
    game::start_fader();
    if cfg.game.enabled && !demo {
        game::spawn(cfg.game.port);
    }
    if !demo && fanctl_hw::is_elevated() {
        platform::upgrade_autostart();
    }
    if !cfg.autostart_offered && !demo {
        cfg.autostart_offered = true;
        match platform::install_autostart(fanctl_hw::is_elevated()) {
            Ok(m) => log::info!("first start: {m}"),
            Err(e) => log::warn!("first start: could not turn on Start with Windows: {e}"),
        }
        let _ = cfg.save(&config_path());
    }
    let start_hidden = minimized_arg || cfg.start_minimized;
    let started = std::time::Instant::now();
    let display_hub: displays::Hub = Arc::new(displays::DisplayHub::default());
    *display_hub.cfg.lock().unwrap_or_else(|e| e.into_inner()) = Some(cfg.clone());
    displays::spawn(display_hub.clone(), demo, hub.clone(), fan_state.clone(), audio.clone(), started);
    let app_state = AppState {
        tx: Mutex::new(tx),
        shared,
        fans: fan_state,
        audio,
        cfg: Mutex::new(cfg),
        elevated: fanctl_hw::is_elevated(),
        demo,
        shut: AtomicBool::new(false),
        fans_started,
        sensors: hub,
        cfg_rev: std::sync::atomic::AtomicU64::new(0),
        active_profile: Mutex::new(String::new()),
        alerts: Mutex::new(Vec::new()),
        conflicts: Mutex::new(Vec::new()),
        openrgb: Arc::new(Mutex::new(None)),
        setup_msg: Arc::new(Mutex::new(String::new())),
        displays: display_hub,
        started,
    };
    if !demo {
        start_builtin_openrgb(&app_state);
        if app_state.cfg.lock().map(|c| c.openrgb.enabled).unwrap_or(false) {
            watch_openrgb(&app_state);
        }
    }

    let demo_flag = demo;
    mousebind::set(&app_state.cfg.lock().map(|c| c.mouse.buttons.clone()).unwrap_or_default());
    let hotkey = app_state.cfg.lock().map(|c| c.overlay.hotkey.clone()).unwrap_or_default();
    let app = tauri::Builder::default()
        .register_uri_scheme_protocol("arkfx", |_ctx, req| imports::protocol(&req))
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        flip_overlay(app);
                    }
                })
                .build(),
        )
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            state,
            get_config,
            set_config,
            rescan,
            identify,
            cs2_setup,
            import_effect,
            remove_effect,
            custom_frame,
            game_test,
            kb,
            kb_layout,
            initial_page,
            fans_pause,
            autostart,
            set_autostart,
            restart_admin,
            sensors_state,
            apply_profile,
            running_programs,
            toggle_overlay,
            mouse_find,
            mouse_apply,
            sensor_log,
            reveal_logs,
            setup_status,
            setup_install,
            hardware_scan,
            reveal_openrgb_logs,
            displays_state,
            display_preview,
            displays_rescan,
            asus_usb_report,
            update_check,
            open_release,
            quit
        ])
        .setup(move |app| {
            use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
            use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
            let open = MenuItem::with_id(app, "open", "Open ArkSense", true, None::<&str>)?;
            let boot = CheckMenuItem::with_id(app, "boot", "Start with Windows", true, platform::autostart_installed(), None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit ArkSense", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&open, &boot, &sep, &quit_item])?;
            let boot_item = boot.clone();
            let mut tray = TrayIconBuilder::with_id("main").tooltip("ArkSense").menu(&menu);
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.on_menu_event(move |app, ev| match ev.id.as_ref() {
                "open" => show_main(app),
                "boot" => {
                    let on = !platform::autostart_installed();
                    let elevated = app.state::<AppState>().elevated;
                    let res = if on { platform::install_autostart(elevated).map(|_| ()) } else { platform::remove_autostart() };
                    if let Err(e) = res {
                        log::warn!("Start with Windows: {e}");
                    }
                    let _ = boot_item.set_checked(platform::autostart_installed());
                }
                "quit" => {
                    app.state::<AppState>().shutdown();
                    app.exit(0);
                }
                _ => {}
            })
            .on_tray_icon_event(|tray, ev| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                    show_main(tray.app_handle());
                }
            })
            .build(app)?;
            // The in-game overlay: an ordinary always-on-top window that clicks pass
            // through. Nothing is injected into games, so anti-cheat has nothing to see.
            let overlay = tauri::WebviewWindowBuilder::new(app, "overlay", tauri::WebviewUrl::App("overlay.html".into()))
                .title("ArkSense overlay")
                .inner_size(240.0, 220.0)
                .decorations(false)
                .transparent(true)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .shadow(false)
                .focused(false)
                .visible(false)
                .build();
            if let Err(e) = overlay {
                log::warn!("overlay window: {e}");
            }
            {
                use tauri_plugin_global_shortcut::GlobalShortcutExt;
                if !hotkey.trim().is_empty() {
                    if let Err(e) = app.global_shortcut().register(hotkey.as_str()) {
                        log::warn!("overlay shortcut {hotkey}: {e}");
                    }
                }
            }
            watch::spawn(app.handle().clone());
            if !demo_flag {
                mousebind::spawn();
            }
            if !start_hidden {
                show_main(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let st = window.state::<AppState>();
                let keep = st.cfg.lock().map(|c| c.keep_running_on_close).unwrap_or(true);
                if keep {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    st.shutdown();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("ArkSense window");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            app.state::<AppState>().shutdown();
        }
    });
}
