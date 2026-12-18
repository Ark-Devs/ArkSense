//! The interface between the control logic and a hardware backend.
//!
//! The real backend (Windows, NCT6798D through PawnIO) lives in `fanctl-hw`.
//! [`MockHardware`] here lets the engine and CLI be tested on any OS.

use crate::state::{SavedChannel, SavedState};
use anyhow::{bail, Result};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub struct ChannelReading {
    /// Fan speed, if a fan is connected and reporting.
    pub rpm: Option<u32>,
    /// What the chip is actually outputting right now (0–100%).
    pub duty_pct: f32,
    /// True when the channel is in manual mode (we, or someone else, control it).
    pub manual: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    /// Temperature sensors by name, in °C.
    pub temps: BTreeMap<String, f32>,
    pub channels: Vec<ChannelReading>,
    /// Readings that aren't used for fan control: voltages, more CPU
    /// temperatures, clocks and power. Display only.
    pub extra: Vec<ExtraReading>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtraReading {
    /// Stable id, e.g. "volt/vcore".
    pub key: String,
    pub label: String,
    /// "voltage", "temperature", "clock" or "power".
    pub kind: &'static str,
    pub value: f32,
    pub unit: &'static str,
}

pub trait FanHardware: Send {
    /// One line saying what was found, e.g. "Nuvoton NCT6798D at 0x290".
    fn describe(&self) -> String;
    fn channel_count(&self) -> usize;
    /// False when the chip is not one we have register maps for: monitor only.
    fn writes_allowed(&self) -> bool;
    fn read(&mut self) -> Result<Snapshot>;
    /// Put a channel in manual mode. The first time, its BIOS settings are saved
    /// so they can be put back.
    fn take_control(&mut self, ch: usize) -> Result<()>;
    /// Is the channel still in manual mode? (Sleep/resume or other software can undo it.)
    fn is_manual(&mut self, ch: usize) -> Result<bool>;
    /// Set duty (0–100%). The channel must be under our control.
    fn set_duty(&mut self, ch: usize, pct: f32) -> Result<()>;
    /// Give one channel back to the BIOS settings saved by `take_control`.
    fn release(&mut self, ch: usize) -> Result<()>;
    /// Give every channel we touched back to the BIOS.
    fn release_all(&mut self) -> Result<()>;
    /// What we saved, for writing to disk (crash recovery).
    fn saved_state(&self) -> SavedState;
    /// Write saved BIOS settings back (used after a crash, from the file on disk).
    fn restore_from(&mut self, state: &SavedState) -> Result<()>;
}

/// A fake chip for tests and for trying the app on a machine without the board.
pub struct MockHardware {
    pub temps: BTreeMap<String, f32>,
    pub mode: Vec<u8>,
    pub pwm: Vec<u8>,
    saved: BTreeMap<usize, SavedChannel>,
}

impl MockHardware {
    pub fn new(channels: usize) -> Self {
        let mut temps = BTreeMap::new();
        temps.insert("CPUTIN".into(), 45.0);
        temps.insert("SYSTIN".into(), 32.0);
        temps.insert("cpu_package".into(), 48.0);
        MockHardware {
            temps,
            mode: vec![0x40; channels],
            pwm: vec![128; channels],
            saved: BTreeMap::new(),
        }
    }
}

impl FanHardware for MockHardware {
    fn describe(&self) -> String {
        format!(
            "Mock chip with {} channels (no real hardware)",
            self.mode.len()
        )
    }
    fn channel_count(&self) -> usize {
        self.mode.len()
    }
    fn writes_allowed(&self) -> bool {
        true
    }
    fn read(&mut self) -> Result<Snapshot> {
        let channels = (0..self.mode.len())
            .map(|i| ChannelReading {
                rpm: Some(300 + self.pwm[i] as u32 * 6),
                duty_pct: crate::pwm_to_percent(self.pwm[i]),
                manual: self.mode[i] & 0xF0 == 0,
            })
            .collect();
        Ok(Snapshot {
            temps: self.temps.clone(),
            channels,
            extra: Vec::new(),
        })
    }
    fn take_control(&mut self, ch: usize) -> Result<()> {
        if ch >= self.mode.len() {
            bail!("no channel {}", ch + 1)
        }
        self.saved.entry(ch).or_insert(SavedChannel {
            index: ch,
            mode_reg: self.mode[ch],
            pwm_reg: self.pwm[ch],
        });
        self.mode[ch] &= 0x0F;
        Ok(())
    }
    fn is_manual(&mut self, ch: usize) -> Result<bool> {
        Ok(self.mode[ch] & 0xF0 == 0)
    }
    fn set_duty(&mut self, ch: usize, pct: f32) -> Result<()> {
        if !self.saved.contains_key(&ch) {
            bail!("channel {} is not under our control", ch + 1)
        }
        self.pwm[ch] = crate::percent_to_pwm(pct);
        Ok(())
    }
    fn release(&mut self, ch: usize) -> Result<()> {
        if let Some(s) = self.saved.remove(&ch) {
            self.pwm[ch] = s.pwm_reg;
            self.mode[ch] = s.mode_reg;
        }
        Ok(())
    }
    fn release_all(&mut self) -> Result<()> {
        let keys: Vec<_> = self.saved.keys().copied().collect();
        for k in keys {
            self.release(k)?;
        }
        Ok(())
    }
    fn saved_state(&self) -> SavedState {
        SavedState::new("mock", 0, self.saved.values().cloned().collect())
    }
    fn restore_from(&mut self, state: &SavedState) -> Result<()> {
        for s in &state.channels {
            self.pwm[s.index] = s.pwm_reg;
            self.mode[s.index] = s.mode_reg;
        }
        self.saved.clear();
        Ok(())
    }
}
