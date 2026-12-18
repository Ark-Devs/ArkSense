//! The config file (`fanctl.toml`). See `fanctl.example.toml` in the repo root.

use crate::curve::Curve;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Lowest duty a pump may ever be set to, whatever the config says. Running an AIO
/// pump slowly is the quickest way to cook a CPU, so this is not configurable.
pub const PUMP_HARD_FLOOR: f32 = 50.0;
/// Lowest duty for a fan unless `allow_stop = true`.
pub const FAN_HARD_FLOOR: f32 = 20.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// How often sensors are read and fans updated.
    #[serde(default = "d_poll")]
    pub poll_interval_ms: u64,
    /// If any sensor used by a curve reaches this, every controlled channel goes to 100%.
    #[serde(default = "d_critical")]
    pub critical_temp_c: f32,
    /// If a channel's sensors can't be read this many polls in a row, that channel goes to 100%.
    #[serde(default = "d_fail_ticks")]
    pub sensor_fail_ticks: u32,
    /// Allow writing to a Super I/O chip other than the NCT6798D. Leave false.
    #[serde(default)]
    pub allow_untested_chip: bool,
    /// Must be set to true (after checking channel numbers with `fanctl identify`)
    /// before `fanctl run` writes anything. Until then it only simulates.
    #[serde(default)]
    pub channels_checked: bool,
    #[serde(default, rename = "channel")]
    pub channels: Vec<ChannelConfig>,
}

fn d_poll() -> u64 {
    1000
}
fn d_critical() -> f32 {
    90.0
}
fn d_fail_ticks() -> u32 {
    3
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChannelKind {
    Fan,
    Pump,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChannelMode {
    /// Leave the channel to the BIOS (Q-Fan / Smart Fan IV). We never touch it.
    Bios,
    /// Constant duty.
    Fixed,
    /// Duty follows a temperature curve.
    Curve,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChannelConfig {
    /// Channel number as shown by `fanctl monitor` (1–7 on the NCT6798D).
    pub index: usize,
    /// Your label, e.g. "CPU_FAN" or "AIO_PUMP".
    pub name: String,
    #[serde(default = "d_kind")]
    pub kind: ChannelKind,
    pub mode: ChannelMode,
    /// Sensor names (from `fanctl monitor`). The hottest one drives the curve.
    #[serde(default)]
    pub sensors: Vec<String>,
    pub curve: Option<Curve>,
    pub fixed_duty: Option<f32>,
    /// Never go below this duty. Defaults: fan 25%, pump 70%.
    pub min_duty: Option<f32>,
    /// Only slow down once the temperature has dropped this far below the point that
    /// set the current speed. Stops fans hunting up and down.
    #[serde(default = "d_hyst")]
    pub hysteresis_c: f32,
    /// Largest duty increase per poll (%). Big by default so fans react fast to heat.
    #[serde(default = "d_up")]
    pub max_step_up: f32,
    /// Largest duty decrease per poll (%). Small by default so fans wind down gently.
    #[serde(default = "d_down")]
    pub max_step_down: f32,
    /// Let a fan go below 20% (some fans stop). Ignored for pumps.
    #[serde(default)]
    pub allow_stop: bool,
}

fn d_kind() -> ChannelKind {
    ChannelKind::Fan
}
fn d_hyst() -> f32 {
    3.0
}
fn d_up() -> f32 {
    15.0
}
fn d_down() -> f32 {
    3.0
}

impl ChannelConfig {
    /// The lowest duty this channel may get, after hard floors.
    pub fn effective_min(&self) -> f32 {
        match self.kind {
            ChannelKind::Pump => self.min_duty.unwrap_or(70.0).max(PUMP_HARD_FLOOR),
            ChannelKind::Fan => {
                let m = self.min_duty.unwrap_or(25.0);
                if self.allow_stop {
                    m.max(0.0)
                } else {
                    m.max(FAN_HARD_FLOOR)
                }
            }
        }
    }

    /// Zero-based channel index.
    pub fn idx0(&self) -> usize {
        self.index - 1
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading config {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("in config {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let cfg: Config = toml::from_str(text)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Check the config makes sense. `channel_count` is checked separately by the
    /// caller once the chip is known (see [`Config::check_channels`]).
    pub fn validate(&self) -> Result<()> {
        if !(250..=10_000).contains(&self.poll_interval_ms) {
            bail!("poll_interval_ms must be 250–10000");
        }
        if !(50.0..=105.0).contains(&self.critical_temp_c) {
            bail!("critical_temp_c must be 50–105 °C");
        }
        if self.sensor_fail_ticks == 0 || self.sensor_fail_ticks > 30 {
            bail!("sensor_fail_ticks must be 1–30");
        }
        let mut seen = std::collections::BTreeSet::new();
        for ch in &self.channels {
            let n = &ch.name;
            if ch.index == 0 {
                bail!("channel '{n}': index starts at 1");
            }
            if !seen.insert(ch.index) {
                bail!("channel {} is listed twice", ch.index);
            }
            if !(0.0..=20.0).contains(&ch.hysteresis_c) {
                bail!("channel '{n}': hysteresis_c must be 0–20");
            }
            if !(1.0..=100.0).contains(&ch.max_step_up)
                || !(1.0..=100.0).contains(&ch.max_step_down)
            {
                bail!("channel '{n}': max_step_up / max_step_down must be 1–100");
            }
            if let Some(m) = ch.min_duty {
                if !(0.0..=100.0).contains(&m) {
                    bail!("channel '{n}': min_duty must be 0–100");
                }
            }
            match ch.mode {
                ChannelMode::Bios => {}
                ChannelMode::Fixed => {
                    let Some(d) = ch.fixed_duty else {
                        bail!("channel '{n}': mode = \"fixed\" needs fixed_duty");
                    };
                    if !(0.0..=100.0).contains(&d) {
                        bail!("channel '{n}': fixed_duty must be 0–100");
                    }
                }
                ChannelMode::Curve => {
                    let Some(c) = &ch.curve else {
                        bail!("channel '{n}': mode = \"curve\" needs a curve");
                    };
                    c.validate().with_context(|| format!("channel '{n}'"))?;
                    if ch.sensors.is_empty() {
                        bail!("channel '{n}': mode = \"curve\" needs at least one sensor");
                    }
                }
            }
        }
        Ok(())
    }

    /// Check every channel index exists on the detected chip.
    pub fn check_channels(&self, channel_count: usize) -> Result<()> {
        for ch in &self.channels {
            if ch.index > channel_count {
                bail!(
                    "channel '{}' has index {}, but the chip only has {} channels",
                    ch.name,
                    ch.index,
                    channel_count
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../../../fanctl.example.toml");

    #[test]
    fn example_config_parses() {
        let c = Config::parse(EXAMPLE).expect("example config must be valid");
        c.check_channels(7).unwrap();
        assert!(!c.channels.is_empty());
    }

    #[test]
    fn pump_floor_cannot_be_lowered() {
        let c = Config::parse(
            r#"
            [[channel]]
            index = 7
            name = "pump"
            kind = "pump"
            mode = "fixed"
            fixed_duty = 10
            min_duty = 5
        "#,
        )
        .unwrap();
        assert_eq!(c.channels[0].effective_min(), PUMP_HARD_FLOOR);
    }

    #[test]
    fn fan_floor_unless_allow_stop() {
        let c = Config::parse(
            r#"
            [[channel]]
            index = 1
            name = "a"
            mode = "fixed"
            fixed_duty = 50
            min_duty = 0
            [[channel]]
            index = 2
            name = "b"
            mode = "fixed"
            fixed_duty = 50
            min_duty = 0
            allow_stop = true
        "#,
        )
        .unwrap();
        assert_eq!(c.channels[0].effective_min(), FAN_HARD_FLOOR);
        assert_eq!(c.channels[1].effective_min(), 0.0);
    }

    #[test]
    fn rejects_duplicates_and_missing_curve() {
        assert!(Config::parse("[[channel]]\nindex=1\nname='a'\nmode='bios'\n[[channel]]\nindex=1\nname='b'\nmode='bios'").is_err());
        assert!(
            Config::parse("[[channel]]\nindex=1\nname='a'\nmode='curve'\nsensors=['x']").is_err()
        );
        assert!(Config::parse(
            "[[channel]]\nindex=1\nname='a'\nmode='curve'\ncurve=[[30,20],[60,80]]"
        )
        .is_err());
        assert!(Config::parse("bogus_key = 1").is_err());
    }
}
