//! The saved-BIOS-settings file.
//!
//! When we first take a channel, its original mode and PWM registers are written to
//! `%ProgramData%\fanctl\saved-state.json`. A clean exit restores them and deletes the
//! file. If the file is still there on the next start, the last run did not exit
//! cleanly, so we restore from it before doing anything else. `fanctl restore` does
//! the same by hand.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedChannel {
    /// Zero-based channel index.
    pub index: usize,
    /// Original fan-mode register (0x?02). Upper nibble is the BIOS mode (e.g. 4 = Smart Fan IV).
    pub mode_reg: u8,
    /// Original PWM command register (0x?09).
    pub pwm_reg: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedState {
    pub chip: String,
    pub hwm_base: u16,
    pub saved_at_unix: u64,
    pub channels: Vec<SavedChannel>,
}

impl SavedState {
    pub fn new(chip: &str, hwm_base: u16, mut channels: Vec<SavedChannel>) -> Self {
        channels.sort_by_key(|c| c.index);
        let saved_at_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        SavedState {
            chip: chip.into(),
            hwm_base,
            saved_at_unix,
            channels,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.channels.is_empty()
    }

    /// Write atomically (temp file + rename) so a crash mid-write can't leave junk.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Option<Self>> {
        match std::fs::read(path) {
            Ok(b) => Ok(Some(
                serde_json::from_slice(&b)
                    .with_context(|| format!("reading {}", path.display()))?,
            )),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn delete(path: &Path) {
        let _ = std::fs::remove_file(path);
    }
}

/// `%ProgramData%\fanctl` on Windows, `./fanctl-data` elsewhere (mock/testing).
pub fn data_dir() -> PathBuf {
    if let Some(pd) = std::env::var_os("ProgramData") {
        PathBuf::from(pd).join("fanctl")
    } else {
        PathBuf::from("fanctl-data")
    }
}

pub fn state_path() -> PathBuf {
    data_dir().join("saved-state.json")
}
pub fn default_config_path() -> PathBuf {
    data_dir().join("fanctl.toml")
}
pub fn log_path() -> PathBuf {
    data_dir().join("fanctl.log")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let dir = std::env::temp_dir().join(format!("fanctl-test-{}", std::process::id()));
        let p = dir.join("s.json");
        let s = SavedState::new(
            "x",
            0x290,
            vec![SavedChannel {
                index: 1,
                mode_reg: 0x40,
                pwm_reg: 0x80,
            }],
        );
        s.save(&p).unwrap();
        assert_eq!(SavedState::load(&p).unwrap().unwrap(), s);
        SavedState::delete(&p);
        assert!(SavedState::load(&p).unwrap().is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
