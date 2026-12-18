//! Some devices can't be streamed to: the R85 HE keyboard stores lighting
//! changes in the board, and its per-key upload goes to flash and locks up the
//! USB endpoint if sent often (see Sharkfin's PROTOCOL.md, "Per-key colour").
//! For those we pick the keyboard's own built-in effect that best matches the
//! scene, and resend only when it really changes.

use crate::color::Rgb;
use crate::effect::{Effect, EffectKind, Inputs};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HwMode {
    Off,
    Static,
    Breathing,
    Spectrum,
    Wave,
}

/// A device-neutral "run this built-in effect" request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HwLighting {
    pub mode: HwMode,
    pub color: Rgb,
    /// True: the device's own rainbow instead of `color`.
    pub rainbow: bool,
    /// 0 (slowest) ..= 4 (fastest).
    pub speed: u8,
    /// 0 ..= 4.
    pub brightness: u8,
}

fn step5(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 4.0).round() as u8
}

/// The closest built-in effect for `effect` right now. For effects that follow
/// live values (temperature, music) this is a static colour taken from the
/// current frame; the engine decides how often to resend it.
pub fn equivalent(effect: &Effect, inp: &Inputs) -> HwLighting {
    let speed = step5(effect.speed);
    // Brightness 0 on these boards is "dim", not "off"; keep at least 1 unless off.
    let brightness = step5(effect.brightness).max(1);
    let base = HwLighting { mode: HwMode::Static, color: effect.color, rainbow: false, speed, brightness };
    match effect.kind {
        EffectKind::Off => HwLighting { mode: HwMode::Off, ..base },
        EffectKind::Static => base,
        EffectKind::Breathing => HwLighting { mode: HwMode::Breathing, ..base },
        EffectKind::Spectrum => HwLighting { mode: HwMode::Spectrum, rainbow: true, ..base },
        EffectKind::RainbowWave => HwLighting { mode: HwMode::Wave, rainbow: true, ..base },
        EffectKind::Gradient => HwLighting { mode: HwMode::Wave, ..base },
        EffectKind::AudioPulse => base,
        EffectKind::Temperature => HwLighting { color: effect.sample_raw(inp, 0.5), ..base },
        // The library effects have no exact match on the keyboard; pick the
        // built-in one that feels closest and keep the colours.
        EffectKind::Matrix | EffectKind::Twinkle | EffectKind::Heartbeat => {
            HwLighting { mode: HwMode::Breathing, ..base }
        }
        EffectKind::Ripple => HwLighting { mode: HwMode::Breathing, rainbow: effect.rainbow, ..base },
        EffectKind::Fire | EffectKind::Candle => {
            HwLighting { mode: HwMode::Breathing, color: effect.color.lerp(effect.color2, 0.5), ..base }
        }
        EffectKind::Aurora | EffectKind::Ocean | EffectKind::Scanner => HwLighting { mode: HwMode::Wave, ..base },
        EffectKind::Meteor => HwLighting { mode: HwMode::Wave, rainbow: effect.rainbow, ..base },
        EffectKind::MusicRainbow => HwLighting { mode: HwMode::Spectrum, rainbow: true, ..base },
        EffectKind::BeatFlash if effect.rainbow => HwLighting { mode: HwMode::Spectrum, rainbow: true, ..base },
        EffectKind::BeatFlash => base,
        EffectKind::Custom => {
            // The keyboard can't stream, so it shows the effect's average colour.
            let f = crate::effect::custom_frame();
            if f.is_empty() {
                base
            } else {
                let n = f.len() as u32;
                let (r, g, b) = f.iter().fold((0u32, 0u32, 0u32), |a, c| (a.0 + c.r as u32, a.1 + c.g as u32, a.2 + c.b as u32));
                HwLighting { color: Rgb::new((r / n) as u8, (g / n) as u8, (b / n) as u8), ..base }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rainbow_wave_maps_to_wave() {
        let e = Effect { kind: EffectKind::RainbowWave, speed: 1.0, ..Default::default() };
        let h = equivalent(&e, &Inputs::default());
        assert_eq!(h.mode, HwMode::Wave);
        assert!(h.rainbow);
        assert_eq!(h.speed, 4);
    }

    #[test]
    fn brightness_never_zero_unless_off() {
        let e = Effect { kind: EffectKind::Static, brightness: 0.0, ..Default::default() };
        assert_eq!(equivalent(&e, &Inputs::default()).brightness, 1);
    }
}
