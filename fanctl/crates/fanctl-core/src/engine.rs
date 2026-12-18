//! The control logic: turns sensor readings into a duty for each channel.
//!
//! Safety rules, in order of priority:
//! 1. If any sensor used by any curve is at or above `critical_temp_c`, every
//!    controlled channel goes straight to 100%.
//! 2. If a curve channel can't read any of its sensors for `sensor_fail_ticks`
//!    polls in a row, that channel goes to 100%.
//! 3. Duty never goes below the channel's floor (fans 20%, pumps 50% at the least).
//! 4. Speed-ups are fast (`max_step_up`), slow-downs gentle (`max_step_down`) and
//!    only happen after the temperature drops by `hysteresis_c`.

use crate::config::{ChannelConfig, ChannelMode, Config};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Curve,
    Fixed,
    /// Holding speed because of hysteresis.
    Holding,
    Critical,
    SensorLost,
}

#[derive(Debug, Clone)]
pub struct Decision {
    /// Zero-based channel index.
    pub ch: usize,
    pub name: String,
    pub duty: f32,
    /// The temperature that drove this decision, if any.
    pub temp: Option<f32>,
    pub reason: Reason,
}

#[derive(Debug, Clone, Default)]
struct ChanState {
    current: Option<f32>,
    /// Temperature at the moment we last changed speed (for hysteresis).
    anchor_temp: f32,
    fail_count: u32,
}

pub struct Engine {
    cfg: Config,
    states: Vec<ChanState>,
}

impl Engine {
    pub fn new(cfg: Config) -> Self {
        let states = vec![ChanState::default(); cfg.channels.len()];
        Engine { cfg, states }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// Channels we will drive (mode fixed or curve).
    pub fn controlled_channels(&self) -> impl Iterator<Item = &ChannelConfig> {
        self.cfg
            .channels
            .iter()
            .filter(|c| c.mode != ChannelMode::Bios)
    }

    fn hottest(temps: &BTreeMap<String, f32>, names: &[String]) -> Option<f32> {
        names
            .iter()
            .filter_map(|n| temps.get(n).copied())
            .filter(|t| t.is_finite())
            .fold(None, |acc, t| Some(acc.map_or(t, |a: f32| a.max(t))))
    }

    /// One poll. Returns a decision for every channel that isn't `mode = "bios"`.
    pub fn tick(&mut self, temps: &BTreeMap<String, f32>) -> Vec<Decision> {
        let critical = self.cfg.critical_temp_c;
        let any_critical = self
            .cfg
            .channels
            .iter()
            .filter(|c| c.mode == ChannelMode::Curve)
            .filter_map(|c| Self::hottest(temps, &c.sensors))
            .any(|t| t >= critical);

        let mut out = Vec::new();
        for (i, ch) in self.cfg.channels.iter().enumerate() {
            if ch.mode == ChannelMode::Bios {
                continue;
            }
            let st = &mut self.states[i];
            let floor = ch.effective_min();
            let temp = Self::hottest(temps, &ch.sensors);

            let (duty, reason) = if any_critical {
                (100.0, Reason::Critical)
            } else {
                match ch.mode {
                    ChannelMode::Fixed => (
                        ch.fixed_duty.unwrap_or(100.0).max(floor).min(100.0),
                        Reason::Fixed,
                    ),
                    ChannelMode::Curve => match temp {
                        None => {
                            st.fail_count += 1;
                            if st.fail_count >= self.cfg.sensor_fail_ticks || st.current.is_none() {
                                (100.0, Reason::SensorLost)
                            } else {
                                (st.current.unwrap_or(100.0), Reason::Holding)
                            }
                        }
                        Some(t) => {
                            st.fail_count = 0;
                            let curve = ch.curve.as_ref().expect("validated");
                            let target = curve.duty_at(t).max(floor).min(100.0);
                            match st.current {
                                None => {
                                    st.anchor_temp = t;
                                    (target, Reason::Curve)
                                }
                                Some(cur) if target >= cur => {
                                    st.anchor_temp = t;
                                    (target.min(cur + ch.max_step_up), Reason::Curve)
                                }
                                Some(cur) => {
                                    if t <= st.anchor_temp - ch.hysteresis_c {
                                        // Cooled enough: step down, and re-anchor so the
                                        // next step needs another drop.
                                        st.anchor_temp = t + ch.hysteresis_c;
                                        (target.max(cur - ch.max_step_down), Reason::Curve)
                                    } else {
                                        (cur, Reason::Holding)
                                    }
                                }
                            }
                        }
                    },
                    ChannelMode::Bios => unreachable!(),
                }
            };
            let duty = duty.clamp(floor, 100.0);
            st.current = Some(duty);
            out.push(Decision {
                ch: ch.idx0(),
                name: ch.name.clone(),
                duty,
                temp,
                reason,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Config {
        Config::parse(
            r#"
            critical_temp_c = 90
            sensor_fail_ticks = 3
            [[channel]]
            index = 1
            name = "cpu"
            mode = "curve"
            sensors = ["a", "b"]
            curve = [[30, 20], [50, 40], [70, 80], [80, 100]]
            min_duty = 25
            hysteresis_c = 3
            max_step_up = 100
            max_step_down = 5
            [[channel]]
            index = 7
            name = "pump"
            kind = "pump"
            mode = "fixed"
            fixed_duty = 100
            [[channel]]
            index = 3
            name = "left alone"
            mode = "bios"
            "#,
        )
        .unwrap()
    }

    fn t(pairs: &[(&str, f32)]) -> BTreeMap<String, f32> {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[test]
    fn bios_channels_are_never_touched() {
        let mut e = Engine::new(cfg());
        let d = e.tick(&t(&[("a", 40.0)]));
        assert_eq!(d.len(), 2);
        assert!(d.iter().all(|x| x.ch != 2));
    }

    #[test]
    fn uses_hottest_sensor_and_floor() {
        let mut e = Engine::new(cfg());
        let d = e.tick(&t(&[("a", 20.0), ("b", 60.0)]));
        assert_eq!(d[0].duty, 60.0);
        let mut e = Engine::new(cfg());
        let d = e.tick(&t(&[("a", 10.0)]));
        assert_eq!(d[0].duty, 25.0, "min_duty floor");
    }

    #[test]
    fn hysteresis_and_gentle_slowdown() {
        let mut e = Engine::new(cfg());
        assert_eq!(e.tick(&t(&[("a", 60.0)]))[0].duty, 60.0);
        // 1 °C cooler: inside hysteresis → hold.
        let d = e.tick(&t(&[("a", 59.0)]));
        assert_eq!(d[0].duty, 60.0);
        assert_eq!(d[0].reason, Reason::Holding);
        // 5 °C cooler: step down by at most 5%.
        let d = e.tick(&t(&[("a", 55.0)]));
        assert_eq!(d[0].duty, 55.0);
        // Hotter again: immediate rise.
        assert_eq!(e.tick(&t(&[("a", 75.0)]))[0].duty, 90.0);
    }

    #[test]
    fn critical_forces_everything_to_full() {
        let mut e = Engine::new(cfg());
        e.tick(&t(&[("a", 40.0)]));
        let d = e.tick(&t(&[("a", 40.0), ("b", 91.0)]));
        assert!(d
            .iter()
            .all(|x| x.duty == 100.0 && x.reason == Reason::Critical));
    }

    #[test]
    fn lost_sensor_goes_full_after_n_ticks() {
        let mut e = Engine::new(cfg());
        e.tick(&t(&[("a", 40.0)]));
        let d1 = e.tick(&t(&[]));
        assert_eq!(d1[0].reason, Reason::Holding);
        e.tick(&t(&[]));
        let d3 = e.tick(&t(&[]));
        assert_eq!(d3[0].duty, 100.0);
        assert_eq!(d3[0].reason, Reason::SensorLost);
    }

    #[test]
    fn no_reading_on_first_tick_is_full_speed() {
        let mut e = Engine::new(cfg());
        let d = e.tick(&t(&[]));
        assert_eq!(d[0].duty, 100.0);
    }

    #[test]
    fn pump_fixed_respects_floor() {
        let mut e = Engine::new(cfg());
        let d = e.tick(&t(&[("a", 40.0)]));
        assert_eq!(d[1].duty, 100.0);
    }
}
