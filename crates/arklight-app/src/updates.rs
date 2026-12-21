//! "A new version is out": looks at the latest release on GitHub.
//!
//! One request to `api.github.com/repos/Ark-Devs/ArkSense/releases/latest`
//! (draft and pre-release versions are never "latest"), at start-up and then at
//! most every six hours, through the curl.exe that Windows 10 and 11 include.
//! Nothing about the PC is sent beyond what any web request carries. Turn it
//! off with "Check for updates" in Settings. ArkSense never downloads or runs
//! the new version itself: the banner opens the release page.

use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const REPO: &str = "Ark-Devs/ArkSense";
const PAGE_PREFIX: &str = "https://github.com/Ark-Devs/ArkSense/releases/";
const EVERY: Duration = Duration::from_secs(6 * 3600);

#[derive(Debug, Clone, Serialize, Default)]
pub struct UpdateInfo {
    pub current: String,
    /// Newest release's version, without the "v". Empty when there is none yet.
    pub latest: String,
    pub newer: bool,
    /// The release page, only ever a page of this repository.
    pub url: String,
    pub name: String,
    /// Why it couldn't check, in words. Empty when it worked.
    pub error: String,
}

static LAST: Mutex<Option<(Instant, UpdateInfo)>> = Mutex::new(None);

/// "v0.7.3" or "0.7.3-beta" -> (0, 7, 3). Anything after the numbers is ignored.
pub fn parse_version(s: &str) -> Option<(u32, u32, u32)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let core = s.split(|c: char| !(c.is_ascii_digit() || c == '.')).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u32>().ok());
    let a = it.next()??;
    let b = it.next().flatten().unwrap_or(0);
    let c = it.next().flatten().unwrap_or(0);
    Some((a, b, c))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

/// Reads GitHub's answer. A release page outside this repository is dropped.
pub fn from_json(body: &str, current: &str) -> Result<UpdateInfo> {
    let v: serde_json::Value = serde_json::from_str(body).context("GitHub's answer wasn't JSON")?;
    if v.get("message").and_then(|m| m.as_str()) == Some("Not Found") {
        // No published release yet.
        return Ok(UpdateInfo { current: current.into(), ..Default::default() });
    }
    let tag = v.get("tag_name").and_then(|t| t.as_str()).context("no version in GitHub's answer")?;
    let latest = tag.trim().trim_start_matches(['v', 'V']).to_string();
    let url = v.get("html_url").and_then(|u| u.as_str()).unwrap_or("");
    let url = if url.starts_with(PAGE_PREFIX) && !url.contains(['"', '<', '>', ' ', '\\']) {
        url.to_string()
    } else {
        format!("{PAGE_PREFIX}latest")
    };
    let name: String = v.get("name").and_then(|n| n.as_str()).unwrap_or("").chars().filter(|c| !c.is_control()).take(80).collect();
    Ok(UpdateInfo { current: current.into(), newer: is_newer(&latest, current), latest, url, name, error: String::new() })
}

fn fetch() -> Result<String> {
    #[cfg(windows)]
    let curl = {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        std::path::PathBuf::from(root).join("System32").join("curl.exe")
    };
    #[cfg(not(windows))]
    let curl = std::path::PathBuf::from("curl");
    let mut cmd = std::process::Command::new(curl);
    cmd.args([
        "-s",
        "--max-time",
        "10",
        "-H",
        "Accept: application/vnd.github+json",
        "-A",
        "ArkSense-update-check",
        &format!("https://api.github.com/repos/{REPO}/releases/latest"),
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let out = cmd.output().context("couldn't run curl")?;
    if !out.status.success() {
        bail!("couldn't reach GitHub");
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The newest release, at most one request every six hours unless `force`.
pub fn check(force: bool) -> UpdateInfo {
    let current = env!("CARGO_PKG_VERSION").to_string();
    if !force {
        if let Some((t, info)) = LAST.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            if t.elapsed() < EVERY {
                return info.clone();
            }
        }
    }
    let info = match fetch().and_then(|b| from_json(&b, &current)) {
        Ok(i) => i,
        Err(e) => UpdateInfo { current: current.clone(), error: format!("{e:#}"), ..Default::default() },
    };
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), info.clone()));
    info
}

/// Opens a release page of this repository in the browser. Any other address is refused.
pub fn open_page(url: &str) -> Result<()> {
    if !url.starts_with(PAGE_PREFIX) || url.contains(['"', '<', '>', ' ', '\\', '^', '&', '|']) {
        bail!("not an ArkSense release page");
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let (verb, target) = (w("open"), w(url));
        let r = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), target.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
        if r as isize <= 32 {
            bail!("Windows couldn't open the browser");
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("xdg-open").arg(url).spawn().context("couldn't open the browser")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare() {
        assert!(is_newer("v0.7.3", "0.7.2"));
        assert!(is_newer("0.8.0", "0.7.9"));
        assert!(is_newer("v1.0", "0.9.9"));
        assert!(!is_newer("v0.7.2", "0.7.2"));
        assert!(!is_newer("v0.7.1", "0.7.2"));
        assert!(!is_newer("nightly", "0.7.2"));
        assert_eq!(parse_version("v0.7.3-beta.1"), Some((0, 7, 3)));
    }

    #[test]
    fn github_answer_is_read() {
        let body = r#"{"tag_name":"v0.7.3","name":"ArkSense 0.7.3","html_url":"https://github.com/Ark-Devs/ArkSense/releases/tag/v0.7.3"}"#;
        let i = from_json(body, "0.7.2").unwrap();
        assert!(i.newer);
        assert_eq!(i.latest, "0.7.3");
        assert_eq!(i.url, "https://github.com/Ark-Devs/ArkSense/releases/tag/v0.7.3");
        let none = from_json(r#"{"message":"Not Found"}"#, "0.7.2").unwrap();
        assert!(!none.newer && none.latest.is_empty());
    }

    #[test]
    fn foreign_links_are_replaced() {
        let body = r#"{"tag_name":"v9.0.0","html_url":"https://example.com/evil"}"#;
        assert_eq!(from_json(body, "0.7.2").unwrap().url, "https://github.com/Ark-Devs/ArkSense/releases/latest");
        assert!(open_page("https://example.com/").is_err());
        assert!(open_page("https://github.com/Ark-Devs/ArkSense/releases/x\"&calc").is_err());
    }
}
