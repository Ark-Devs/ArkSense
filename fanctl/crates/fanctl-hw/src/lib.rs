//! fanctl-hw: the Windows hardware layer.
//!
//! How the hardware is reached:
//!
//! * **PawnIO** (a signed kernel driver, <https://pawnio.eu>) runs small signed
//!   modules. We use two official ones from PawnIO.Modules:
//!   `LpcIO.bin` (Super I/O port access, limited to the chip's own ports) and
//!   `IntelMSR.bin` (read-only use here: CPU package temperature).
//! * The **ISA bus mutex** `Global\Access_ISABUS.HTP.Method` is held around every
//!   chip access, the same convention HWiNFO, LibreHardwareMonitor, AIDA64 and
//!   FanControl use, so we don't corrupt each other's register reads.
//! * The **Nuvoton NCT6798D** Super I/O at 0x2E holds the board's main fan
//!   channels. Register map from the public Linux `nct6775` driver and
//!   LibreHardwareMonitor (both open source); no ASUS code is used.
//!
//! The old WinRing0 driver is deliberately not supported: Microsoft's vulnerable
//! driver blocklist and Defender flag it, and it lets any program poke any port.

use anyhow::Result;
use fanctl_core::hw::FanHardware;
use std::path::PathBuf;

pub mod runner;
pub mod session;

#[cfg(windows)]
mod windows;

/// The PawnIO driver wrapper, for other programs that load their own modules.
#[cfg(windows)]
pub use windows::pawnio::PawnIo;

#[derive(Debug, Clone, Default)]
pub struct OpenOptions {
    /// Let writes happen on a chip other than the NCT6798D.
    pub allow_untested_chip: bool,
    /// Extra folder to look for PawnIO module files in.
    pub module_dir: Option<PathBuf>,
}

/// Open the real hardware (Windows only).
pub fn open(opts: &OpenOptions) -> Result<Box<dyn FanHardware>> {
    #[cfg(windows)]
    {
        Ok(Box::new(windows::nct6798::Nct679x::open(opts)?))
    }
    #[cfg(not(windows))]
    {
        let _ = opts;
        anyhow::bail!("real hardware access only works on Windows. Use --mock to try the app here.")
    }
}

/// True when this process runs as administrator (PawnIO needs it).
pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        windows::elevation::is_elevated()
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// Where we look for `LpcIO.bin` / `IntelMSR.bin`, in order.
pub fn module_search_dirs(extra: Option<&PathBuf>) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(e) = extra {
        v.push(e.clone());
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            v.push(dir.join("modules"));
            v.push(dir.to_path_buf());
        }
    }
    v.push(fanctl_core::state::data_dir().join("modules"));
    v
}

pub fn find_module(name: &str, extra: Option<&PathBuf>) -> Option<PathBuf> {
    module_search_dirs(extra)
        .into_iter()
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}
