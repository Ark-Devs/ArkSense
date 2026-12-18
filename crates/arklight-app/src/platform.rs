//! Small Windows helpers: one instance at a time, restart as administrator,
//! and starting at log-on through Task Scheduler (the only way to start with
//! admin rights, which fan control needs, without a UAC prompt every log-on).

#[cfg(windows)]
mod imp {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const TASK: &str = "ArkSense";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// False when another ArkSense is already running.
    pub fn single_instance() -> bool {
        let name = wide("Local\\ArkSense.SingleInstance");
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if h.is_null() {
                return true; // can't tell; don't block start-up
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(h);
                return false;
            }
            // Keep the handle open for the life of the process.
            true
        }
    }

    /// Start a second copy with admin rights (Windows asks the user first).
    pub fn relaunch_as_admin() -> bool {
        let Ok(exe) = std::env::current_exe() else { return false };
        let exe = wide(&exe.to_string_lossy());
        let verb = wide("runas");
        let args = wide("--after-elevate");
        let r = unsafe {
            ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), exe.as_ptr(), args.as_ptr(), std::ptr::null(), SW_SHOWNORMAL)
        };
        r as isize > 32
    }

    fn schtasks(args: &[&str]) -> std::io::Result<std::process::Output> {
        Command::new("schtasks").args(args).creation_flags(CREATE_NO_WINDOW).output()
    }

    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

    fn reg(args: &[&str]) -> std::io::Result<std::process::Output> {
        Command::new("reg").args(args).creation_flags(CREATE_NO_WINDOW).output()
    }

    fn task_installed() -> bool {
        schtasks(&["/query", "/tn", TASK]).map(|o| o.status.success()).unwrap_or(false)
    }

    fn run_key_installed() -> bool {
        reg(&["query", RUN_KEY, "/v", TASK]).map(|o| o.status.success()).unwrap_or(false)
    }

    pub fn autostart_installed() -> bool {
        run_key_installed() || task_installed()
    }

    /// Admin window: a log-on task with highest rights, so fans work from boot.
    /// Otherwise: the per-user Run key, which needs no admin (lighting from boot,
    /// fans after "Restart as admin").
    pub fn install_autostart(elevated: bool) -> Result<String, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let tr = format!("\"{}\" --minimized", exe.display());
        if !elevated {
            let o = reg(&["add", RUN_KEY, "/v", TASK, "/t", "REG_SZ", "/d", tr.as_str(), "/f"]).map_err(|e| e.to_string())?;
            return if o.status.success() {
                Ok("ArkSense will start with Windows, in the tray. Fans need admin: turn this on from an admin window to include them.".into())
            } else {
                Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
            };
        }
        let _ = reg(&["delete", RUN_KEY, "/v", TASK, "/f"]);
        let mut args = vec!["/create", "/tn", TASK, "/tr", tr.as_str(), "/sc", "onlogon", "/f"];
        if elevated {
            args.extend_from_slice(&["/rl", "highest"]);
        }
        let o = schtasks(&args).map_err(|e| e.to_string())?;
        if o.status.success() {
            Ok(if elevated {
                "ArkSense will start at log-on with admin rights (fans included).".into()
            } else {
                "ArkSense will start at log-on. Fans need admin: do this again from an admin window to include them.".into()
            })
        } else {
            Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
        }
    }

    /// The log-on task for a named user, for installers that run as SYSTEM.
    /// "Run only when the user is logged on" needs no password.
    pub fn install_autostart_for(user: &str) -> Result<String, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let tr = format!("\"{}\" --minimized", exe.display());
        let _ = reg(&["delete", RUN_KEY, "/v", TASK, "/f"]);
        let args = ["/create", "/tn", TASK, "/tr", tr.as_str(), "/sc", "onlogon", "/ru", user, "/it", "/rl", "highest", "/f"];
        let o = schtasks(&args).map_err(|e| e.to_string())?;
        if o.status.success() {
            Ok(format!("ArkSense will start at {user}'s log-on with admin rights."))
        } else {
            Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
        }
    }

    /// Older versions could put ArkSense in the Run key. Windows skips Run-key
    /// entries that need admin, and ArkSense now always does, so swap it for
    /// the log-on task.
    pub fn upgrade_autostart() {
        if run_key_installed() {
            match install_autostart(true) {
                Ok(_) => log::info!("start with Windows moved to the admin log-on task"),
                Err(e) => log::warn!("couldn't move start with Windows to the log-on task: {e}"),
            }
        }
    }

    pub fn remove_autostart() -> Result<(), String> {
        if run_key_installed() {
            let _ = reg(&["delete", RUN_KEY, "/v", TASK, "/f"]);
        }
        if task_installed() {
            let o = schtasks(&["/delete", "/tn", TASK, "/f"]).map_err(|e| e.to_string())?;
            if !o.status.success() {
                return Err(format!(
                    "The admin start task needs an admin window to remove: {}",
                    String::from_utf8_lossy(&o.stderr).trim()
                ));
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn single_instance() -> bool {
        true
    }
    pub fn relaunch_as_admin() -> bool {
        false
    }
    pub fn autostart_installed() -> bool {
        false
    }
    pub fn upgrade_autostart() {}
    pub fn install_autostart_for(_user: &str) -> Result<String, String> {
        Err("Start with Windows is only on Windows.".into())
    }
    pub fn install_autostart(_elevated: bool) -> Result<String, String> {
        Err("Start at log-on is Windows only".into())
    }
    pub fn remove_autostart() -> Result<(), String> {
        Ok(())
    }
}

pub use imp::*;

/// Local time as (hours, minutes, seconds), for screens showing a clock.
#[cfg(windows)]
pub fn local_clock() -> (u8, u8, u8) {
    let mut t = unsafe { std::mem::zeroed::<windows_sys::Win32::Foundation::SYSTEMTIME>() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    (t.wHour as u8, t.wMinute as u8, t.wSecond as u8)
}

/// Seconds since the last keyboard or mouse input, so screens can sleep.
#[cfg(windows)]
pub fn idle_seconds() -> f32 {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if GetLastInputInfo(&mut li) == 0 {
            return 0.0;
        }
        let now = windows_sys::Win32::System::SystemInformation::GetTickCount();
        now.wrapping_sub(li.dwTime) as f32 / 1000.0
    }
}

/// UTC elsewhere (the demo build on Linux); good enough for a preview.
#[cfg(not(windows))]
pub fn local_clock() -> (u8, u8, u8) {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    (((s / 3600) % 24) as u8, ((s / 60) % 60) as u8, (s % 60) as u8)
}

#[cfg(not(windows))]
pub fn idle_seconds() -> f32 {
    0.0
}
