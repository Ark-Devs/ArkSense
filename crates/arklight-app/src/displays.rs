//! Screens: finds them through the display drivers, draws each one's content
//! about ten times a second, and keeps the latest picture for the Displays page.

use arklight_core::config::Config;
use arklight_core::display::{render, DisplaySettings, Frame, Reading, ScreenInputs};
use arklight_core::{Inputs, Rgb};
use arklight_devices::driver::{DisplayDevice, DisplayInfo};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// One screen, as the Displays page sees it.
#[derive(Debug, Clone, Serialize)]
pub struct ScreenView {
    pub key: String,
    pub name: String,
    pub driver: String,
    pub info: DisplayInfo,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct DisplayHub {
    pub screens: Mutex<Vec<ScreenView>>,
    pub notes: Mutex<Vec<String>>,
    pub cfg: Mutex<Option<Config>>,
    pub rescan: AtomicBool,
    pub stop: AtomicBool,
    pub stopped: AtomicBool,
}

pub type Hub = Arc<DisplayHub>;

/// The settings a screen uses: its own, or a first look that suits it.
pub fn settings_for(cfg: &Config, key: &str, info: &DisplayInfo) -> DisplaySettings {
    cfg.displays
        .get(key)
        .cloned()
        .unwrap_or_else(|| if info.oled { DisplaySettings::for_oled() } else { DisplaySettings::default() })
}

/// What a screen needs this instant.
pub fn inputs(cfg: &Config, s: &DisplaySettings, t: f32, sensors: &crate::sensors::Hub, fans: &crate::fans::FanShared, audio: &crate::audio::AudioLevels) -> ScreenInputs {
    let reading = if s.sensor.is_empty() {
        None
    } else {
        sensors.readings.lock().ok().and_then(|r| {
            r.iter().find(|r| r.id == s.sensor).map(|r| Reading {
                label: cfg.sensors.get(&r.id).and_then(|p| p.label.clone()).unwrap_or_else(|| r.label.clone()),
                value: r.value,
                unit: r.unit.clone(),
            })
        })
    };
    let (level, bass) = audio.get();
    ScreenInputs {
        t,
        clock: crate::platform::local_clock(),
        reading,
        effect: Some((cfg.effect.clone(), Inputs { t, audio_level: level, audio_bass: bass, cpu_temp_c: crate::fans::cpu_temp(fans) })),
        idle_s: crate::platform::idle_seconds(),
    }
}

/// Draws a screen's picture for the preview, at most `max_side` pixels across.
pub fn preview(cfg: &Config, key: &str, info: &DisplayInfo, t: f32, sensors: &crate::sensors::Hub, fans: &crate::fans::FanShared, audio: &crate::audio::AudioLevels, max_side: u32) -> Frame {
    let s = settings_for(cfg, key, info);
    let mut s2 = s.clone();
    // The preview doesn't go to sleep, so you can still see what you're setting up.
    s2.sleep_after_min = 0;
    let inp = inputs(cfg, &s2, t, sensors, fans, audio);
    render(info.width, info.height, info.round, &s2, &inp).scaled_to_fit(max_side)
}

pub fn spawn(hub: Hub, demo: bool, sensors: crate::sensors::Hub, fans: crate::fans::FanShared, audio: Arc<crate::audio::AudioLevels>, start: Instant) {
    std::thread::Builder::new()
        .name("arksense-displays".into())
        .spawn(move || run(hub, demo, sensors, fans, audio, start))
        .expect("display thread");
}

struct Live {
    dev: Box<dyn DisplayDevice>,
    info: DisplayInfo,
    last: Option<Frame>,
    last_sent: Option<Instant>,
    brightness: Option<u8>,
    error: Option<String>,
}

fn find(cfg: &Config, demo: bool, hub: &DisplayHub) -> Vec<Live> {
    let scan = arklight_devices::discover_displays(&cfg.drivers, demo);
    for n in &scan.notes {
        log::info!("displays: {n}");
    }
    *hub.notes.lock().unwrap_or_else(|e| e.into_inner()) = scan.notes;
    scan.found
        .into_iter()
        .map(|dev| {
            let info = dev.info();
            log::info!("screen {}: {} x {}", dev.key(), info.width, info.height);
            Live { dev, info, last: None, last_sent: None, brightness: None, error: None }
        })
        .collect()
}

fn publish(hub: &DisplayHub, screens: &[Live]) {
    let v = screens
        .iter()
        .map(|l| {
            let key = l.dev.key();
            ScreenView {
                driver: arklight_devices::driver::owner_of(&key).map(|d| d.id.to_string()).unwrap_or_default(),
                key,
                name: l.dev.name(),
                info: l.info.clone(),
                error: l.error.clone(),
            }
        })
        .collect();
    *hub.screens.lock().unwrap_or_else(|e| e.into_inner()) = v;
}

fn run(hub: Hub, demo: bool, sensors: crate::sensors::Hub, fans: crate::fans::FanShared, audio: Arc<crate::audio::AudioLevels>, start: Instant) {
    let cfg_now = |h: &DisplayHub| h.cfg.lock().unwrap_or_else(|e| e.into_inner()).clone();
    // Wait for the settings to arrive.
    let mut cfg = loop {
        if let Some(c) = cfg_now(&hub) {
            break c;
        }
        if hub.stop.load(Ordering::SeqCst) {
            hub.stopped.store(true, Ordering::SeqCst);
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let mut drivers: BTreeMap<String, serde_json::Value> = cfg.drivers.clone();
    let mut screens = find(&cfg, demo, &hub);
    publish(&hub, &screens);
    while !hub.stop.load(Ordering::SeqCst) {
        let tick = Instant::now();
        if let Some(c) = cfg_now(&hub) {
            cfg = c;
        }
        // Driver settings changed (a WLED matrix added, the test screen turned
        // on) or Rescan pressed: let go of the screens and look again.
        if hub.rescan.swap(false, Ordering::SeqCst) || cfg.drivers != drivers {
            drivers = cfg.drivers.clone();
            for l in screens.iter_mut() {
                let _ = l.dev.release();
            }
            screens = find(&cfg, demo, &hub);
            publish(&hub, &screens);
        }
        let t = start.elapsed().as_secs_f32();
        let mut changed = false;
        for l in screens.iter_mut() {
            let key = l.dev.key();
            let s = settings_for(&cfg, &key, &l.info);
            let min_gap = Duration::from_secs_f32(1.0 / l.info.max_fps.clamp(0.5, 30.0));
            if l.last_sent.is_some_and(|at| at.elapsed() < min_gap) {
                continue;
            }
            let pct = (s.brightness.clamp(0.0, 1.0) * 100.0).round() as u8;
            let inp = inputs(&cfg, &s, t, &sensors, &fans, &audio);
            if l.info.text_only {
                // The screen draws its own text: send a label and a value.
                let (label, value) = arklight_core::display::text_for(&s, &inp);
                let err = l.dev.push_text(&label, &value).err().map(|e| format!("{e:#}"));
                if err != l.error {
                    if let Some(e) = &err {
                        log::warn!("screen {key}: {e}");
                    }
                    l.error = err;
                    changed = true;
                }
                l.last_sent = Some(Instant::now());
                continue;
            }
            let frame = render(l.info.width, l.info.height, l.info.round, &s, &inp);
            // A still picture is sent once a second, not ten times.
            let same = l.last.as_ref() == Some(&frame);
            if same && l.last_sent.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
                continue;
            }
            let res = l.dev.push(&frame).and_then(|_| {
                if l.brightness != Some(pct) {
                    l.brightness = Some(pct);
                    let _ = l.dev.set_brightness(pct);
                }
                Ok(())
            });
            let err = res.err().map(|e| format!("{e:#}"));
            if err != l.error {
                if let Some(e) = &err {
                    log::warn!("screen {key}: {e}");
                }
                l.error = err;
                changed = true;
            }
            l.last = Some(frame);
            l.last_sent = Some(Instant::now());
        }
        if changed {
            publish(&hub, &screens);
        }
        std::thread::sleep(Duration::from_millis(100).saturating_sub(tick.elapsed()));
    }
    for l in screens.iter_mut() {
        let blank = Frame::new(l.info.width, l.info.height, Rgb::BLACK);
        let _ = l.dev.push(&blank);
        let _ = l.dev.release();
    }
    hub.stopped.store(true, Ordering::SeqCst);
}

/// Base64, so a picture can travel to the window in one JSON string.
pub fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn oled_screens_start_with_burn_in_care() {
        let info = DisplayInfo { width: 160, height: 128, round: false, oled: true, max_fps: 10.0, status: arklight_devices::driver::Status::Working, detail: String::new(), text_only: false };
        let s = settings_for(&Config::default(), "virtual:1", &info);
        assert!(s.drift && s.pixel_shift && s.sleep_after_min > 0);
    }
}
