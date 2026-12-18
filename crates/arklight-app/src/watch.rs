//! A slow background loop (every 2 s) for things that watch the rest of the PC:
//! switching profiles when a listed program starts or quits, and temperature
//! alerts. Plus the process list it needs.

use crate::AppState;
use std::collections::HashMap;
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// Lower-case file names of every running program.
#[cfg(windows)]
pub fn running_programs() -> Vec<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            out.push(String::from_utf16_lossy(&e.szExeFile[..len]).to_lowercase());
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(not(windows))]
pub fn running_programs() -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(dir) = std::fs::read_dir("/proc") {
        for e in dir.flatten() {
            if let Ok(s) = std::fs::read_to_string(e.path().join("comm")) {
                out.push(s.trim().to_lowercase());
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Other lighting programs that write to the same devices. Two programs writing to
/// one controller is what makes lights flicker between their colours.
pub fn conflicts(running: &[String]) -> Vec<String> {
    const KNOWN: &[(&str, &str)] = &[
        ("signalrgb", "SignalRGB"),
        ("armourycrate", "Armoury Crate"),
        ("lightingservice.exe", "ASUS LightingService (part of Armoury Crate)"),
        ("aurasync", "ASUS Aura Sync"),
        ("icue", "Corsair iCUE"),
        ("nzxt cam", "NZXT CAM"),
        ("lghub", "Logitech G HUB"),
        ("razer synapse", "Razer Synapse"),
        ("msi.centralserver", "MSI Center"),
        ("mysticlight", "MSI Mystic Light"),
        ("rgbfusion", "Gigabyte RGB Fusion"),
        ("openrgb", "OpenRGB"),
    ];
    let mut out: Vec<String> = Vec::new();
    for p in running {
        for (needle, name) in KNOWN {
            if p.starts_with(needle) && !out.iter().any(|o| o == name) {
                out.push((*name).to_string());
            }
        }
    }
    out
}

pub fn spawn(app: AppHandle) {
    std::thread::Builder::new()
        .name("arksense-watch".into())
        .spawn(move || run(app))
        .expect("watch thread");
}

fn run(app: AppHandle) {
    let mut last_target: Option<String> = None;
    // Alerts fire once on the way up and re-arm 3 degrees below the limit.
    let mut armed: HashMap<String, bool> = HashMap::new();
    loop {
        std::thread::sleep(Duration::from_secs(2));
        let st = app.state::<AppState>();
        if st.shut.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let cfg = st.cfg.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let running = running_programs();
        *st.conflicts.lock().unwrap_or_else(|e| e.into_inner()) = conflicts(&running);

        if cfg.profile_auto && !cfg.profiles.is_empty() {
            let target = arklight_core::config::pick_profile(&cfg, &running).map(|p| p.name.clone());
            // Only act when the answer changes, so picking a profile by hand sticks
            // until a listed program starts or quits.
            if target != last_target {
                last_target = target.clone();
                if let Some(name) = target {
                    if *st.active_profile.lock().unwrap_or_else(|e| e.into_inner()) != name {
                        log::info!("switching to profile {name}");
                        let _ = st.apply_profile(&name);
                    }
                }
            }
        }

        for (i, a) in cfg.alerts.iter().enumerate() {
            let key = format!("{i}:{}", a.sensor);
            if !a.enabled || a.sensor.is_empty() {
                continue;
            }
            let Some(v) = st.sensors.value(&a.sensor) else { continue };
            let arm = armed.entry(key).or_insert(true);
            if *arm && v > a.above {
                *arm = false;
                let name = st.sensors.label_of(&a.sensor, &cfg);
                let body = format!("{name} is at {v:.0}, above your limit of {:.0}.", a.above);
                log::warn!("alert: {body}");
                st.push_alert(body.clone());
                notify(&app, "ArkSense", &body);
            } else if v < a.above - 3.0 {
                *arm = true;
            }
        }
    }
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        log::warn!("notification: {e}");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn spots_other_lighting_apps() {
        let r = vec!["explorer.exe".to_string(), "signalrgb.exe".into(), "lightingservice.exe".into(), "signalrgblauncher.exe".into()];
        assert_eq!(super::conflicts(&r), vec!["SignalRGB".to_string(), "ASUS LightingService (part of Armoury Crate)".to_string()]);
        assert!(super::conflicts(&["chrome.exe".to_string()]).is_empty());
    }
}
