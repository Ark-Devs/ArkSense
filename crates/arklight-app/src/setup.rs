//! The extra pieces ArkSense needs on a PC, and how it gets them:
//!
//! * PawnIO, the signed driver fan control and the CPU and board sensors use.
//!   Its setup program ships beside arksense.exe in `redist\` (the copy
//!   LibreHardwareMonitor ships, PawnIO 2.1.0), and the signed modules
//!   `LpcIO.bin` and `IntelMSR.bin` (PawnIO.Modules 0.2.11) in `modules\`.
//! * OpenRGB, for RAM and the many brands ArkSense has no driver for. It isn't
//!   shipped: ArkSense downloads the official 1.1 build, checks it against a
//!   known SHA-256, unpacks it into its own folder and runs it hidden as a
//!   local SDK server, with its own settings folder so a separate OpenRGB
//!   install is left alone. It is stopped when ArkSense quits.

#![cfg_attr(not(windows), allow(dead_code, unused_imports))]

use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub const OPENRGB_VERSION: &str = "1.1";
pub const OPENRGB_URL: &str = "https://codeberg.org/OpenRGB/OpenRGB/releases/download/release_1.1/OpenRGB_1.1_Windows_64_8e16de2.zip";
/// From the Chocolatey openrgb.portable 1.1.0 package, which checks the same file.
pub const OPENRGB_SHA256: &str = "63291726c6fc84eb479ef2ee752e97e1187f6ce9c49fd27eee40ded588a8172a";
pub const PAWNIO_ARGS: &str = "-install -silent";

/// Where downloaded parts (OpenRGB) live. The MSI makes a `components` folder
/// beside arksense.exe, because its setup steps run as SYSTEM and can't reach
/// your own AppData; other installs keep using AppData.
pub fn components_dir() -> PathBuf {
    let beside = exe_dir().join("components");
    if beside.is_dir() {
        beside
    } else {
        arklight_core::config::data_dir().join("components")
    }
}

fn openrgb_dir() -> PathBuf {
    components_dir().join("openrgb")
}

pub fn openrgb_config_dir() -> PathBuf {
    components_dir().join("openrgb-settings")
}

fn exe_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default()
}

/// OpenRGB.exe that ArkSense downloaded, if any.
pub fn openrgb_exe() -> Option<PathBuf> {
    find_file(&openrgb_dir(), "OpenRGB.exe", 3)
        .or_else(|| find_file(&arklight_core::config::data_dir().join("components").join("openrgb"), "OpenRGB.exe", 3))
}

fn find_file(dir: &Path, name: &str, depth: u32) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.is_file() && p.file_name().map(|f| f.eq_ignore_ascii_case(name)).unwrap_or(false) {
            return Some(p);
        }
        if p.is_dir() {
            subdirs.push(p);
        }
    }
    if depth == 0 {
        return None;
    }
    subdirs.into_iter().find_map(|d| find_file(&d, name, depth - 1))
}

/// OpenRGB reads RAM over SMBus through PawnIO and loads the SMBus modules
/// from its own folder. Its build should carry them; if it doesn't, copy in
/// the same signed files ArkSense ships (PawnIO.Modules 0.2.11, the version
/// OpenRGB's own source tree carries).
pub fn add_smbus_modules(openrgb_exe: &Path) -> Vec<String> {
    let mut added = Vec::new();
    let Some(dir) = openrgb_exe.parent() else { return added };
    for name in ["SmbusI801.bin", "SmbusPIIX4.bin", "SmbusNCT6793.bin", "SmbusIntelSkylakeIMC.bin"] {
        let dst = dir.join(name);
        if dst.is_file() {
            continue;
        }
        if let Some(src) = fanctl_hw::find_module(name, None) {
            if std::fs::copy(&src, &dst).is_ok() {
                added.push(name.to_string());
            }
        }
    }
    added
}

pub fn openrgb_log_dir() -> PathBuf {
    openrgb_config_dir().join("logs")
}

pub fn pawnio_setup_exe() -> Option<PathBuf> {
    let p = exe_dir().join("redist").join("PawnIO_setup.exe");
    p.is_file().then_some(p)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum Driver {
    Installed,
    Missing,
    /// Present, but only admin can open it.
    NeedsAdmin,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub pawnio: Driver,
    pub pawnio_setup_bundled: bool,
    pub modules: bool,
    pub openrgb_installed: bool,
    pub openrgb_running: bool,
    pub openrgb_version: &'static str,
    pub elevated: bool,
}

pub fn status() -> Status {
    Status {
        pawnio: pawnio_state(),
        pawnio_setup_bundled: pawnio_setup_exe().is_some(),
        modules: fanctl_hw::find_module("LpcIO.bin", None).is_some(),
        openrgb_installed: openrgb_exe().is_some(),
        openrgb_running: openrgb_listening(6742),
        openrgb_version: OPENRGB_VERSION,
        elevated: fanctl_hw::is_elevated(),
    }
}

pub fn openrgb_listening(port: u16) -> bool {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(150)).is_ok()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    let d = sha2::Sha256::digest(bytes);
    d.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Storage::FileSystem::*;
    use windows_sys::Win32::System::JobObjects::*;
    use windows_sys::Win32::System::Threading::*;
    use windows_sys::Win32::UI::Shell::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn pawnio_state() -> Driver {
        let name = wide(r"\\?\GLOBALROOT\Device\PawnIO");
        let h = unsafe {
            CreateFileW(name.as_ptr(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, std::ptr::null_mut())
        };
        if h != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(h) };
            return Driver::Installed;
        }
        match unsafe { GetLastError() } {
            2 | 3 => Driver::Missing,
            5 => Driver::NeedsAdmin,
            _ => Driver::Unknown,
        }
    }

    /// Runs PawnIO's own setup, asking Windows for admin rights if needed,
    /// and waits for it. Returns PawnIO's exit code.
    pub fn install_pawnio() -> Result<u32> {
        let exe = pawnio_setup_exe().context("PawnIO_setup.exe isn't in the redist folder beside arksense.exe")?;
        let file = wide(&exe.to_string_lossy());
        let params = wide(PAWNIO_ARGS);
        let verb = wide(if fanctl_hw::is_elevated() { "open" } else { "runas" });
        let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = params.as_ptr();
        info.nShow = SW_HIDE;
        if unsafe { ShellExecuteExW(&mut info) } == 0 {
            bail!("Windows didn't start PawnIO's setup (admin rights were refused, or it was blocked)");
        }
        if info.hProcess.is_null() {
            bail!("PawnIO's setup started but couldn't be followed");
        }
        unsafe { WaitForSingleObject(info.hProcess, 5 * 60 * 1000) };
        let mut code: u32 = 0;
        unsafe {
            GetExitCodeProcess(info.hProcess, &mut code);
            CloseHandle(info.hProcess);
        }
        Ok(code)
    }

    fn system32(tool: &str) -> PathBuf {
        let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        root.join("System32").join(tool)
    }

    /// Downloads the official OpenRGB build, checks it, and unpacks it.
    /// Uses the curl.exe and tar.exe that Windows 10 and 11 include.
    pub fn install_openrgb(say: &dyn Fn(&str)) -> Result<PathBuf> {
        let dir = components_dir();
        std::fs::create_dir_all(&dir)?;
        let zip = dir.join("openrgb-download.zip");
        say(&format!("Downloading OpenRGB {OPENRGB_VERSION} from codeberg.org…"));
        let out = Command::new(system32("curl.exe"))
            .args(["-L", "--fail", "--silent", "--show-error", "--retry", "2", "-o"])
            .arg(&zip)
            .arg(OPENRGB_URL)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .context("couldn't run Windows' curl.exe")?;
        if !out.status.success() {
            let _ = std::fs::remove_file(&zip);
            bail!("the download failed: {}", String::from_utf8_lossy(&out.stderr).trim());
        }
        say("Checking the download…");
        let bytes = std::fs::read(&zip)?;
        let got = sha256_hex(&bytes);
        if got != OPENRGB_SHA256 {
            let _ = std::fs::remove_file(&zip);
            bail!("the download didn't match the official OpenRGB {OPENRGB_VERSION} file, so it was deleted (got {got})");
        }
        say("Unpacking…");
        let dest = openrgb_dir();
        let _ = std::fs::remove_dir_all(&dest);
        std::fs::create_dir_all(&dest)?;
        let out = Command::new(system32("tar.exe"))
            .arg("-xf")
            .arg(&zip)
            .arg("-C")
            .arg(&dest)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .context("couldn't run Windows' tar.exe")?;
        let _ = std::fs::remove_file(&zip);
        if !out.status.success() {
            bail!("unpacking failed: {}", String::from_utf8_lossy(&out.stderr).trim());
        }
        let exe = openrgb_exe().context("OpenRGB.exe wasn't in the download")?;
        add_smbus_modules(&exe);
        std::fs::write(
            dest.join("WHERE-THIS-CAME-FROM.txt"),
            format!("OpenRGB {OPENRGB_VERSION}, downloaded by ArkSense from\n{OPENRGB_URL}\nSHA-256 {OPENRGB_SHA256}\n\nOpenRGB is GPL-2.0 software by the OpenRGB project. Source: https://codeberg.org/OpenRGB/OpenRGB\n"),
        )?;
        say("OpenRGB is ready.");
        Ok(exe)
    }

    pub struct Running {
        child: std::process::Child,
        _job: HANDLE,
    }

    unsafe impl Send for Running {}

    impl Drop for Running {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    /// Starts OpenRGB hidden as a local SDK server. It is tied to ArkSense
    /// with a job object, so it also stops if ArkSense crashes.
    const WEBVIEW2_KEYS: [&str; 3] = [
        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
        r"HKLM\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
        r"HKCU\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    ];

    pub fn webview2_installed() -> bool {
        WEBVIEW2_KEYS.iter().any(|k| {
            Command::new(system32("reg.exe"))
                .args(["query", k, "/v", "pv"])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map(|o| {
                    let t = String::from_utf8_lossy(&o.stdout);
                    o.status.success() && !t.contains("0.0.0.0")
                })
                .unwrap_or(false)
        })
    }

    /// Microsoft's small WebView2 bootstrapper, which downloads and installs
    /// the runtime the window needs. Windows 11 already has it.
    pub fn install_webview2() -> Result<()> {
        if webview2_installed() {
            return Ok(());
        }
        let tmp = std::env::temp_dir().join("MicrosoftEdgeWebview2Setup.exe");
        let out = Command::new(system32("curl.exe"))
            .args(["-L", "--fail", "--silent", "--show-error", "--retry", "2", "-o"])
            .arg(&tmp)
            .arg("https://go.microsoft.com/fwlink/p/?LinkId=2124703")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .context("couldn't run Windows' curl.exe")?;
        if !out.status.success() {
            bail!("the WebView2 download failed: {}", String::from_utf8_lossy(&out.stderr).trim());
        }
        let st = Command::new(&tmp).args(["/silent", "/install"]).status().context("couldn't start the WebView2 setup")?;
        let _ = std::fs::remove_file(&tmp);
        if !st.success() && !webview2_installed() {
            bail!("WebView2 setup ended with code {:?}", st.code());
        }
        Ok(())
    }

    pub fn start_openrgb(exe: &Path, port: u16) -> Result<Running> {
        let cfg = openrgb_config_dir();
        std::fs::create_dir_all(&cfg)?;
        let child = Command::new(exe)
            .args(["--server", "--server-host", "127.0.0.1", "--server-port", &port.to_string(), "--noautoconnect", "--config"])
            .arg(&cfg)
            .current_dir(exe.parent().unwrap_or(Path::new(".")))
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .context("couldn't start OpenRGB")?;
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if !job.is_null() {
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            unsafe {
                SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(), std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32);
                use std::os::windows::io::AsRawHandle;
                AssignProcessToJobObject(job, child.as_raw_handle() as HANDLE);
            }
        }
        Ok(Running { child, _job: job })
    }
}

#[cfg(windows)]
pub use win::{install_openrgb, install_pawnio, install_webview2, pawnio_state, start_openrgb, Running};
#[cfg(not(windows))]
pub fn install_webview2() -> Result<()> {
    Ok(())
}

#[cfg(not(windows))]
pub fn pawnio_state() -> Driver {
    Driver::Unknown
}
#[cfg(not(windows))]
pub fn install_pawnio() -> Result<u32> {
    bail!("PawnIO is Windows only")
}
#[cfg(not(windows))]
pub fn install_openrgb(_say: &dyn Fn(&str)) -> Result<PathBuf> {
    bail!("the built-in OpenRGB is Windows only")
}
#[cfg(not(windows))]
pub struct Running;
#[cfg(not(windows))]
pub fn start_openrgb(_exe: &Path, _port: u16) -> Result<Running> {
    bail!("the built-in OpenRGB is Windows only")
}

/// What PawnIO's setup exit code means.
pub fn pawnio_result(code: u32) -> Result<String, String> {
    match code {
        0 => Ok("PawnIO is installed.".into()),
        3010 => Ok("PawnIO is installed. Restart Windows to finish.".into()),
        1223 => Err("Admin rights were refused, so PawnIO wasn't installed.".into()),
        c => Err(format!("PawnIO's setup ended with code {c}.")),
    }
}

/// `arksense.exe --install-component pawnio|openrgb`, used by the installer.
/// Prints progress and returns the process exit code.
pub fn cli(component: &str) -> i32 {
    match component {
        "pawnio" if pawnio_state() != Driver::Missing => {
            println!("PawnIO is already installed.");
            0
        }
        "pawnio" => match install_pawnio() {
            Ok(c) => match pawnio_result(c) {
                Ok(m) => {
                    println!("{m}");
                    0
                }
                Err(m) => {
                    eprintln!("{m}");
                    c as i32
                }
            },
            Err(e) => {
                eprintln!("{e:#}");
                1
            }
        },
        "openrgb" => match install_openrgb(&|m| println!("{m}")) {
            Ok(_) => 0,
            Err(e) => {
                eprintln!("OpenRGB: {e:#}");
                1
            }
        },
        "webview2" => match install_webview2() {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("WebView2: {e:#}");
                1
            }
        },
        other => {
            eprintln!("unknown component {other}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_of_known_input() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn pawnio_codes() {
        assert!(pawnio_result(0).is_ok());
        assert!(pawnio_result(3010).unwrap().contains("Restart"));
        assert!(pawnio_result(1223).is_err());
    }
}
