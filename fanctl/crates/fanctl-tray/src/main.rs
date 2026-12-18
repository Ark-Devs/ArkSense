//! fanctl-tray: runs your fan curves in the background with a tray icon.
//!
//! Menu: live status, Pause (hand everything back to the BIOS), Reload config,
//! Open config folder, Exit (restores BIOS fan control).

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("fanctl-tray only runs on Windows. Use `fanctl --mock run` to try the logic here.");
}

#[cfg(windows)]
fn main() {
    if let Err(e) = app::run() {
        app::message_box("fanctl", &format!("{e:#}"));
        std::process::exit(1);
    }
}

#[cfg(windows)]
mod app {
    use anyhow::{Context, Result};
    use fanctl_core::config::Config;
    use fanctl_core::state::{data_dir, default_config_path, log_path};
    use fanctl_hw::runner::{self, RunOptions, TickInfo};
    use fanctl_hw::session::{restore_now, Session, STOP};
    use std::io::Write;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIconBuilder};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn message_box(title: &str, text: &str) {
        let t = wide(title);
        let m = wide(text);
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                m.as_ptr(),
                t.as_ptr(),
                MB_OK | MB_ICONINFORMATION,
            )
        };
    }

    fn log(line: &str) {
        let _ = std::fs::create_dir_all(data_dir());
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path())
        {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let _ = writeln!(f, "[{now}] {line}");
        }
    }

    /// A simple fan icon, drawn in code so there is no image file to ship.
    fn make_icon() -> Icon {
        const N: usize = 32;
        let mut rgba = vec![0u8; N * N * 4];
        let c = (N as f32 - 1.0) / 2.0;
        for y in 0..N {
            for x in 0..N {
                let dx = x as f32 - c;
                let dy = y as f32 - c;
                let r = (dx * dx + dy * dy).sqrt();
                let a = dy.atan2(dx);
                let blade = ((a * 3.0).sin() > 0.35) && r > 4.0 && r < 13.0;
                let ring = (13.5..15.5).contains(&r);
                let hub = r < 4.0;
                if ring || blade || hub {
                    let i = (y * N + x) * 4;
                    rgba[i..i + 4].copy_from_slice(&[0x2E, 0xC4, 0xE6, 0xFF]);
                }
            }
        }
        Icon::from_rgba(rgba, N as u32, N as u32).expect("icon")
    }

    #[derive(Default)]
    struct Status {
        short: String,
        long: String,
    }

    fn summarize(t: &TickInfo<'_>) -> (String, String) {
        let mut long = String::new();
        if t.dry_run {
            long.push_str("SIMULATION: nothing is being written.\n");
        }
        if t.paused {
            long.push_str("Paused: the BIOS is in control.\n");
        }
        for w in t.warnings {
            long.push_str(&format!("! {w}\n"));
        }
        long.push_str("\nTemperatures:\n");
        for (k, v) in &t.snapshot.temps {
            long.push_str(&format!("  {k}: {v:.0} °C\n"));
        }
        long.push_str("\nChannels:\n");
        for d in t.decisions {
            let rpm = t
                .snapshot
                .channels
                .get(d.ch)
                .and_then(|c| c.rpm)
                .map(|r| format!("{r} rpm"))
                .unwrap_or("- rpm".into());
            long.push_str(&format!(
                "  {} (ch {}): {:.0}%  {rpm}  [{:?}]\n",
                d.name,
                d.ch + 1,
                d.duty,
                d.reason
            ));
        }
        let cpu = t
            .snapshot
            .temps
            .get("cpu_package")
            .or_else(|| t.snapshot.temps.get("CPUTIN"));
        let mut short = String::from("fanctl");
        if t.paused {
            short.push_str(" (paused)");
        } else if t.dry_run {
            short.push_str(" (simulating)");
        }
        if let Some(c) = cpu {
            short.push_str(&format!(" | CPU {c:.0}°C"));
        }
        for d in t.decisions.iter().take(4) {
            short.push_str(&format!(" | ch{} {:.0}%", d.ch + 1, d.duty));
        }
        short.truncate(120);
        (short, long)
    }

    /// Hidden top-level window: the only way a GUI process hears about log-off /
    /// shutdown (WM_ENDSESSION), so we can hand fans back to the BIOS in time.
    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_QUERYENDSESSION => 1,
            WM_ENDSESSION => {
                if wp != 0 {
                    restore_now();
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    fn create_hidden_window() {
        unsafe {
            let class = wide("fanctl-tray-hidden");
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(
                    std::ptr::null(),
                ),
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class.as_ptr(),
            };
            RegisterClassW(&wc);
            CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                wc.hInstance,
                std::ptr::null(),
            );
        }
    }

    pub fn run() -> Result<()> {
        let cfg_path = default_config_path();
        if !cfg_path.exists() {
            std::fs::create_dir_all(data_dir())?;
            std::fs::write(&cfg_path, include_str!("../../../fanctl.example.toml"))?;
            message_box(
                "fanctl",
                &format!(
                    "Created a starter config at\n{}\n\nIt only simulates until you check channel numbers with `fanctl identify` and set channels_checked = true.",
                    cfg_path.display()
                ),
            );
        }
        Config::load(&cfg_path)?; // fail early with a clear message

        let hw =
            fanctl_hw::open(&fanctl_hw::OpenOptions::default()).context("opening the fan chip")?;
        log(&hw.describe());

        let status = Arc::new(Mutex::new(Status {
            short: "fanctl: starting".into(),
            ..Default::default()
        }));
        let pause = Arc::new(AtomicBool::new(false));
        let reload = Arc::new(AtomicBool::new(false));
        let exit = Arc::new(AtomicBool::new(false));

        // Worker thread owns the Session for the whole app lifetime, so the
        // hardware is restored when it ends, even by panic.
        let worker = {
            let (status, pause, reload, exit) =
                (status.clone(), pause.clone(), reload.clone(), exit.clone());
            let cfg_path = cfg_path.clone();
            std::thread::spawn(move || {
                let session = match Session::start(hw) {
                    Ok((s, rec)) => {
                        if let Some(r) = rec {
                            log(&r);
                        }
                        s
                    }
                    Err(e) => {
                        status.lock().unwrap().short =
                            format!("fanctl stopped: {e:#}").chars().take(120).collect();
                        log(&format!("start failed: {e:#}"));
                        return;
                    }
                };
                while !exit.load(Ordering::SeqCst) && !STOP.load(Ordering::SeqCst) {
                    reload.store(false, Ordering::SeqCst);
                    let cfg = match Config::load(&cfg_path) {
                        Ok(c) => c,
                        Err(e) => {
                            let msg = format!("config error: {e:#}");
                            log(&msg);
                            let _ = session.release_all();
                            *status.lock().unwrap() = Status {
                                short: "fanctl: config error, BIOS in control".into(),
                                long: msg,
                            };
                            // Wait for a reload or exit.
                            while !reload.load(Ordering::SeqCst)
                                && !exit.load(Ordering::SeqCst)
                                && !STOP.load(Ordering::SeqCst)
                            {
                                std::thread::sleep(Duration::from_millis(200));
                            }
                            continue;
                        }
                    };
                    let res = runner::run(
                        &session,
                        cfg,
                        RunOptions {
                            dry_run: false,
                            pause: Some(&pause),
                            stop: Some(&reload),
                        },
                        |t| {
                            let (short, long) = summarize(t);
                            *status.lock().unwrap() = Status { short, long };
                        },
                    );
                    if let Err(e) = res {
                        let msg = format!("stopped: {e:#}");
                        log(&msg);
                        let _ = session.release_all();
                        *status.lock().unwrap() = Status {
                            short: "fanctl stopped, BIOS in control".into(),
                            long: msg,
                        };
                        while !reload.load(Ordering::SeqCst)
                            && !exit.load(Ordering::SeqCst)
                            && !STOP.load(Ordering::SeqCst)
                        {
                            std::thread::sleep(Duration::from_millis(200));
                        }
                    }
                    if exit.load(Ordering::SeqCst) {
                        reload.store(true, Ordering::SeqCst);
                    }
                }
                drop(session); // restores BIOS control
            })
        };

        create_hidden_window();

        let menu = Menu::new();
        let status_item = MenuItem::new("Starting…", true, None);
        let pause_item = CheckMenuItem::new("Pause (let the BIOS control fans)", true, false, None);
        let reload_item = MenuItem::new("Reload config", true, None);
        let open_item = MenuItem::new("Open config folder", true, None);
        let exit_item = MenuItem::new("Exit (give fans back to the BIOS)", true, None);
        menu.append_items(&[
            &status_item,
            &PredefinedMenuItem::separator(),
            &pause_item,
            &reload_item,
            &open_item,
            &PredefinedMenuItem::separator(),
            &exit_item,
        ])?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("fanctl")
            .with_icon(make_icon())
            .build()?;

        unsafe { SetTimer(std::ptr::null_mut(), 0, 1000, None) };
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        loop {
            let r = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
            if r <= 0 {
                break;
            }
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            while let Ok(ev) = MenuEvent::receiver().try_recv() {
                if ev.id == exit_item.id() {
                    exit.store(true, Ordering::SeqCst);
                    reload.store(true, Ordering::SeqCst);
                } else if ev.id == pause_item.id() {
                    pause.store(pause_item.is_checked(), Ordering::SeqCst);
                } else if ev.id == reload_item.id() {
                    reload.store(true, Ordering::SeqCst);
                } else if ev.id == open_item.id() {
                    let _ = std::process::Command::new("explorer")
                        .arg(data_dir())
                        .spawn();
                } else if ev.id == status_item.id() {
                    let long = status.lock().unwrap().long.clone();
                    message_box("fanctl status", &long);
                }
            }
            if exit.load(Ordering::SeqCst) || STOP.load(Ordering::SeqCst) || worker.is_finished() {
                break;
            }
            let short = status.lock().unwrap().short.clone();
            let _ = tray.set_tooltip(Some(&short));
            status_item.set_text(format!("{short}  (click for details)"));
        }
        let crashed = worker.is_finished() && !exit.load(Ordering::SeqCst);
        exit.store(true, Ordering::SeqCst);
        reload.store(true, Ordering::SeqCst);
        let _ = worker.join();
        drop(tray);
        if crashed {
            let s = status.lock().unwrap_or_else(|e| e.into_inner());
            let text = if s.long.is_empty() {
                s.short.clone()
            } else {
                s.long.clone()
            };
            message_box(
                "fanctl stopped",
                &format!(
                    "{text}\n\nFans are back under BIOS control. Details: {}",
                    log_path().display()
                ),
            );
        }
        Ok(())
    }
}
