//! Lighting effects.
//!
//! Every LED the app can stream to sits somewhere on one shared "sync line"
//! (0.0 = first device, 1.0 = last), so a wave really flows across the whole
//! PC instead of each device running its own copy. An effect is a pure function
//! of (time, live inputs, position on that line) -> colour.

use crate::color::Rgb;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectKind {
    Off,
    Static,
    Breathing,
    Spectrum,
    RainbowWave,
    Gradient,
    AudioPulse,
    Temperature,
    // 0.6.0 library
    Matrix,
    Fire,
    Aurora,
    Ripple,
    Twinkle,
    Meteor,
    Candle,
    Ocean,
    Heartbeat,
    Scanner,
    MusicRainbow,
    BeatFlash,
    /// An effect file you imported (a SignalRGB-style HTML effect), drawn by
    /// the window and handed to the engine frame by frame.
    Custom,
}

impl EffectKind {
    pub const ALL: [EffectKind; 20] = [
        EffectKind::Static,
        EffectKind::Breathing,
        EffectKind::Spectrum,
        EffectKind::RainbowWave,
        EffectKind::Gradient,
        EffectKind::Aurora,
        EffectKind::Ocean,
        EffectKind::Candle,
        EffectKind::Twinkle,
        EffectKind::Matrix,
        EffectKind::Fire,
        EffectKind::Meteor,
        EffectKind::Ripple,
        EffectKind::Scanner,
        EffectKind::Heartbeat,
        EffectKind::AudioPulse,
        EffectKind::MusicRainbow,
        EffectKind::BeatFlash,
        EffectKind::Temperature,
        EffectKind::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            EffectKind::Off => "Off",
            EffectKind::Static => "Static",
            EffectKind::Breathing => "Breathing",
            EffectKind::Spectrum => "Spectrum",
            EffectKind::RainbowWave => "Rainbow wave",
            EffectKind::Gradient => "Gradient flow",
            EffectKind::AudioPulse => "Music",
            EffectKind::Temperature => "CPU temperature",
            EffectKind::Matrix => "Matrix rain",
            EffectKind::Fire => "Fire",
            EffectKind::Aurora => "Aurora",
            EffectKind::Ripple => "Ripple",
            EffectKind::Twinkle => "Starfield",
            EffectKind::Meteor => "Meteor",
            EffectKind::Candle => "Candle",
            EffectKind::Ocean => "Ocean",
            EffectKind::Heartbeat => "Heartbeat",
            EffectKind::Scanner => "Scanner",
            EffectKind::MusicRainbow => "Music rainbow",
            EffectKind::BeatFlash => "Beat flash",
            EffectKind::Custom => "Imported effect",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            EffectKind::Off => "All lights off",
            EffectKind::Static => "One solid colour",
            EffectKind::Breathing => "Slow fade in and out",
            EffectKind::Spectrum => "Every light cycles through all colours together",
            EffectKind::RainbowWave => "A rainbow that flows across the whole PC",
            EffectKind::Gradient => "Your two colours sliding across the PC",
            EffectKind::AudioPulse => "Reacts to whatever is playing",
            EffectKind::Temperature => "Cool colour when idle, hot colour under load",
            EffectKind::Matrix => "Green code trickling down every light",
            EffectKind::Fire => "Flickering flames from deep red to yellow",
            EffectKind::Aurora => "Slow drifting curtains of two colours",
            EffectKind::Ripple => "Rings that spread out from random spots",
            EffectKind::Twinkle => "Stars blinking over a dark sky",
            EffectKind::Meteor => "A bright streak with a sparkling tail",
            EffectKind::Candle => "Warm, gentle candle flicker",
            EffectKind::Ocean => "Rolling waves of blue and teal",
            EffectKind::Heartbeat => "A double pulse from the middle out",
            EffectKind::Scanner => "A light sweeping back and forth",
            EffectKind::MusicRainbow => "A rainbow bar that grows with the volume",
            EffectKind::BeatFlash => "The whole PC flashes on every kick drum",
            EffectKind::Custom => "An effect file you imported",
        }
    }

    /// Effects that need Windows' playback audio.
    pub fn uses_audio(self) -> bool {
        matches!(self, EffectKind::AudioPulse | EffectKind::MusicRainbow | EffectKind::BeatFlash | EffectKind::Custom)
    }

    /// Which of the shared controls this effect uses.
    pub fn uses_color(self) -> bool {
        !matches!(
            self,
            EffectKind::Off | EffectKind::Spectrum | EffectKind::RainbowWave | EffectKind::MusicRainbow
        )
    }
    pub fn uses_color2(self) -> bool {
        matches!(
            self,
            EffectKind::Gradient
                | EffectKind::Temperature
                | EffectKind::Fire
                | EffectKind::Aurora
                | EffectKind::Twinkle
                | EffectKind::Candle
                | EffectKind::Ocean
        )
    }
    pub fn uses_speed(self) -> bool {
        !matches!(
            self,
            EffectKind::Off
                | EffectKind::Static
                | EffectKind::AudioPulse
                | EffectKind::Temperature
                | EffectKind::MusicRainbow
                | EffectKind::BeatFlash
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effect {
    pub kind: EffectKind,
    pub color: Rgb,
    pub color2: Rgb,
    /// 0..1, 0.5 is a comfortable default.
    pub speed: f32,
    /// Master brightness 0..1.
    pub brightness: f32,
    /// How many rainbow repeats fit on the sync line.
    pub wave_size: f32,
    /// Temperature effect: at or below this it shows `color`.
    pub temp_low_c: f32,
    /// Temperature effect: at or above this it shows `color2`.
    pub temp_high_c: f32,
    /// How busy effects like Matrix rain, Starfield and Meteor are, 0..1.
    pub density: f32,
    /// Ripple, Starfield, Meteor and Beat flash: random rainbow colours instead of `color`.
    pub rainbow: bool,
    /// Which imported effect plays, when `kind` is Custom.
    pub custom: String,
}

impl Default for Effect {
    fn default() -> Self {
        Effect {
            kind: EffectKind::RainbowWave,
            color: Rgb::new(0x6C, 0x5C, 0xFF),
            color2: Rgb::new(0x00, 0xE0, 0xC0),
            speed: 0.5,
            brightness: 0.85,
            wave_size: 1.0,
            temp_low_c: 40.0,
            temp_high_c: 80.0,
            density: 0.5,
            rainbow: false,
            custom: String::new(),
        }
    }
}

/// Live values that some effects react to.
#[derive(Debug, Clone, Copy, Default)]
pub struct Inputs {
    /// Seconds since the engine started.
    pub t: f32,
    /// Overall loudness of what is playing, 0..1 (already smoothed).
    pub audio_level: f32,
    /// Low-frequency energy 0..1 (kick drums, bass).
    pub audio_bass: f32,
    /// CPU package temperature, when the fan module can read it.
    pub cpu_temp_c: Option<f32>,
}

impl Effect {
    /// Seconds-to-cycles factor: speed 0 is very slow, 1 is fast.
    fn rate(&self) -> f32 {
        0.03 + self.speed.clamp(0.0, 1.0).powf(1.5) * 0.6
    }

    /// How many cells fit on the sync line for the cell-based effects.
    fn cells(&self) -> f32 {
        (40.0 * self.wave_size.max(0.25)).round()
    }

    /// Colour of one LED at `pos` (0..1 on the sync line), before brightness.
    pub fn sample_raw(&self, inp: &Inputs, pos: f32) -> Rgb {
        let t = inp.t;
        match self.kind {
            EffectKind::Off => Rgb::BLACK,
            EffectKind::Static => self.color,
            EffectKind::Breathing => {
                // Ease in and out, never fully black so it reads as "breathing".
                let phase = (t * self.rate() * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                self.color.scale(0.08 + 0.92 * phase * phase)
            }
            EffectKind::Spectrum => Rgb::from_hsv(t * self.rate() * 0.5, 1.0, 1.0),
            EffectKind::RainbowWave => {
                let h = pos * self.wave_size.max(0.1) - t * self.rate();
                Rgb::from_hsv(h, 1.0, 1.0)
            }
            EffectKind::Gradient => {
                let x = (pos * self.wave_size.max(0.1) - t * self.rate()).rem_euclid(1.0);
                // Triangle so both ends of the line meet without a seam.
                let k = if x < 0.5 { x * 2.0 } else { 2.0 - x * 2.0 };
                self.color.lerp(self.color2, k)
            }
            EffectKind::AudioPulse => {
                // A bar that grows out from the middle of the line with the bass,
                // over a dim glow that follows overall loudness.
                let reach = inp.audio_bass.clamp(0.0, 1.0);
                let dist = (pos - 0.5).abs() * 2.0;
                let glow = 0.06 + 0.25 * inp.audio_level.clamp(0.0, 1.0);
                if reach > 0.01 && dist <= reach {
                    let edge = 1.0 - (dist / reach.max(0.001)) * 0.4;
                    self.color.scale(edge.max(glow))
                } else {
                    self.color.scale(glow)
                }
            }
            EffectKind::Temperature => match inp.cpu_temp_c {
                Some(c) => {
                    let span = (self.temp_high_c - self.temp_low_c).max(1.0);
                    self.color.lerp(self.color2, (c - self.temp_low_c) / span)
                }
                // No sensor (fan module not running as admin): show the cool colour.
                None => self.color,
            },
            EffectKind::Matrix => {
                let x = pos * self.cells();
                let i = x.floor() as i32 as u32;
                let ph = t * self.rate() * 4.0 * (0.6 + hash(i, 1) * 0.8) + hash(i, 2);
                let k = ph.floor() as i32 as u32;
                let f = ph - ph.floor();
                if hash(i, k ^ 0x51) < 0.2 + self.density * 0.7 {
                    if f < 0.06 {
                        self.color.lerp(Rgb::WHITE, 0.6)
                    } else {
                        self.color.scale(0.03 + 0.97 * (1.0 - f).powi(3))
                    }
                } else {
                    self.color.scale(0.03)
                }
            }
            EffectKind::Fire => {
                let x = pos * self.cells();
                let r = self.rate();
                let heat = noise2(x * 0.5, t * (0.6 + r * 6.0), 3) * 0.65
                    + noise2(x * 1.7, t * (1.2 + r * 11.0) + 30.0, 4) * 0.35;
                let heat = heat.clamp(0.0, 1.0).powf(1.3);
                if heat < 0.4 {
                    Rgb::BLACK.lerp(self.color, heat / 0.4)
                } else if heat < 0.8 {
                    self.color.lerp(self.color2, (heat - 0.4) / 0.4)
                } else {
                    self.color2.lerp(Rgb::new(255, 240, 200), (heat - 0.8) / 0.2 * 0.6)
                }
            }
            EffectKind::Aurora => {
                let x = pos * self.cells();
                let r = self.rate();
                let a = noise2(x * 0.15, t * r * 1.5, 5);
                let b = noise2(x * 0.3 + 7.0, t * r * 2.3, 6);
                self.color.lerp(self.color2, smooth(a)).scale(0.2 + 0.8 * smooth(b))
            }
            EffectKind::Ripple => {
                let rr = self.rate() * 3.0;
                let now = t * rr;
                let mut best = Rgb::BLACK;
                let mut best_v = 0.0f32;
                for j in 0..3 {
                    let k = now.floor() - j as f32;
                    let age = now - k;
                    let id = k as i32 as u32;
                    let center = hash(id, 7);
                    let radius = age * 0.25;
                    let w = 0.03 + self.density * 0.06;
                    let d = ((pos - center).abs() - radius) / w;
                    let v = (-d * d).exp() * (1.0 - age / 3.0).max(0.0).powi(2);
                    if v > best_v {
                        best_v = v;
                        best = if self.rainbow { Rgb::from_hsv(hash(id, 8), 1.0, 1.0) } else { self.color };
                    }
                }
                best.scale(0.03 + 0.97 * best_v)
            }
            EffectKind::Twinkle => {
                let x = pos * self.cells();
                let i = x.floor() as i32 as u32;
                let sky = self.color2.scale(0.08);
                if hash(i, 11) < 0.15 + self.density * 0.7 {
                    let ph = t * self.rate() * (1.5 + hash(i, 12)) + hash(i, 13);
                    let s = (ph * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                    let star = if self.rainbow { Rgb::from_hsv(hash(i, 14), 0.8, 1.0) } else { self.color };
                    sky.lerp(star, s.powi(6))
                } else {
                    sky
                }
            }
            EffectKind::Meteor => {
                let head = (t * self.rate() * 0.8).rem_euclid(1.0);
                let d = (head - pos).rem_euclid(1.0);
                let tail = 0.12 + self.density * 0.35;
                let base = if self.rainbow { Rgb::from_hsv(head, 1.0, 1.0) } else { self.color };
                if d < 0.012 {
                    base.lerp(Rgb::WHITE, 0.5)
                } else if d < tail {
                    let cell = (pos * self.cells()).floor() as i32 as u32;
                    let sparkle = 0.55 + 0.45 * hash(cell, (t * 20.0).floor() as i32 as u32);
                    base.scale((1.0 - d / tail).powi(2) * sparkle)
                } else {
                    Rgb::BLACK
                }
            }
            EffectKind::Candle => {
                let r = self.rate();
                let n1 = noise2(pos * 3.0, t * (2.0 + r * 8.0), 9);
                let n2 = noise2(pos * 3.0 + 11.0, t * (5.0 + r * 15.0), 10);
                self.color.lerp(self.color2, n2 * 0.6).scale(0.5 + 0.32 * n1 + 0.18 * n2)
            }
            EffectKind::Ocean => {
                let r = self.rate();
                let ws = self.wave_size.max(0.1);
                let w1 = ((pos * ws * 2.0 - t * r) * std::f32::consts::TAU).sin();
                let w2 = ((pos * ws * 3.3 + t * r * 0.7) * std::f32::consts::TAU + 1.3).sin();
                let m = (w1 + w2) * 0.25 + 0.5;
                self.color.lerp(self.color2, m).scale(0.45 + 0.55 * m)
            }
            EffectKind::Heartbeat => {
                let bpm = 50.0 + self.speed.clamp(0.0, 1.0) * 90.0;
                let ph = (t * bpm / 60.0 - (pos - 0.5).abs() * 0.15).rem_euclid(1.0);
                let g = |c: f32, w: f32| {
                    let d = (ph - c) / w;
                    (-d * d).exp()
                };
                self.color.scale((g(0.08, 0.045).max(0.7 * g(0.3, 0.045))).max(0.06))
            }
            EffectKind::Scanner => {
                let p = (t * self.rate() * 1.2).rem_euclid(2.0);
                let x = if p < 1.0 { p } else { 2.0 - p };
                let w = 0.04 + self.density * 0.12;
                let v = (1.0 - (pos - x).abs() / w).max(0.0).powf(1.5);
                self.color.scale(0.03 + 0.97 * v)
            }
            EffectKind::MusicRainbow => {
                let reach = (inp.audio_level * 1.4).clamp(0.0, 1.0);
                let d = (pos - 0.5).abs() * 2.0;
                let c = Rgb::from_hsv(pos * self.wave_size.max(0.1) + t * 0.05, 1.0, 1.0);
                if reach > 0.01 && d <= reach {
                    c.scale(1.0 - (d / reach) * 0.3)
                } else {
                    c.scale(0.04 + 0.2 * inp.audio_bass.clamp(0.0, 1.0))
                }
            }
            EffectKind::Custom => custom_sample(pos),
            EffectKind::BeatFlash => {
                let c = if self.rainbow { Rgb::from_hsv(t * 0.08, 1.0, 1.0) } else { self.color };
                c.scale(0.05 + 0.95 * inp.audio_bass.clamp(0.0, 1.0).powf(1.5))
            }
        }
    }

    pub fn sample(&self, inp: &Inputs, pos: f32) -> Rgb {
        self.sample_raw(inp, pos).scale(self.brightness)
    }

    /// Fill `out` for LEDs spread evenly from `start` to `start + span`.
    pub fn render_span(&self, inp: &Inputs, start: f32, span: f32, reverse: bool, out: &mut [Rgb]) {
        let n = out.len().max(1) as f32;
        for (i, px) in out.iter_mut().enumerate() {
            let mut f = (i as f32 + 0.5) / n;
            if reverse {
                f = 1.0 - f;
            }
            *px = self.sample(inp, start + span * f);
        }
    }
}

/// The latest frame of the imported effect, left to right across its canvas,
/// and when it arrived.
static CUSTOM: std::sync::Mutex<(Vec<Rgb>, Option<std::time::Instant>)> = std::sync::Mutex::new((Vec::new(), None));

pub fn set_custom_frame(cols: Vec<Rgb>) {
    if let Ok(mut c) = CUSTOM.lock() {
        *c = (cols, Some(std::time::Instant::now()));
    }
}

/// The imported effect's frame, or nothing if it stopped sending (2 s).
pub fn custom_frame() -> Vec<Rgb> {
    match CUSTOM.lock() {
        Ok(c) if c.1.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(2)) => c.0.clone(),
        _ => Vec::new(),
    }
}

fn custom_sample(pos: f32) -> Rgb {
    let Ok(c) = CUSTOM.lock() else { return Rgb::BLACK };
    if c.0.is_empty() || !c.1.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(2)) {
        return Rgb::BLACK;
    }
    let n = c.0.len();
    let x = (pos.clamp(0.0, 1.0) * n as f32 - 0.5).max(0.0);
    let i = (x.floor() as usize).min(n - 1);
    let j = (i + 1).min(n - 1);
    c.0[i].lerp(c.0[j], x - x.floor())
}

/// A repeatable pseudo-random number in 0..1 for a pair of integers. The UI
/// has the same function so previews match the real lights.
pub fn hash(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Smooth value noise in 0..1 over (x, y).
pub fn noise2(x: f32, y: f32, seed: u32) -> f32 {
    let xi = x.floor();
    let yi = y.floor();
    let fx = smooth(x - xi);
    let fy = smooth(y - yi);
    let (xa, ya) = (xi as i32 as u32, yi as i32 as u32);
    let at = |dx: u32, dy: u32| hash(xa.wrapping_add(dx) ^ seed.wrapping_mul(0x632B_E5AB), ya.wrapping_add(dy));
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let bot = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    top + (bot - top) * fy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_is_static() {
        let e = Effect { kind: EffectKind::Static, brightness: 1.0, ..Default::default() };
        let a = e.sample(&Inputs { t: 0.0, ..Default::default() }, 0.1);
        let b = e.sample(&Inputs { t: 9.0, ..Default::default() }, 0.9);
        assert_eq!(a, b);
        assert_eq!(a, e.color);
    }

    #[test]
    fn wave_differs_along_line() {
        let e = Effect { kind: EffectKind::RainbowWave, ..Default::default() };
        let i = Inputs::default();
        assert_ne!(e.sample(&i, 0.0), e.sample(&i, 0.33));
    }

    #[test]
    fn temperature_blends() {
        let e = Effect { kind: EffectKind::Temperature, brightness: 1.0, ..Default::default() };
        let cold = e.sample(&Inputs { cpu_temp_c: Some(20.0), ..Default::default() }, 0.5);
        let hot = e.sample(&Inputs { cpu_temp_c: Some(95.0), ..Default::default() }, 0.5);
        assert_eq!(cold, e.color);
        assert_eq!(hot, e.color2);
    }

    #[test]
    fn audio_silence_is_dim() {
        let e = Effect { kind: EffectKind::AudioPulse, brightness: 1.0, color: Rgb::WHITE, ..Default::default() };
        let quiet = e.sample(&Inputs::default(), 0.5);
        assert!(quiet.r < 40);
        let loud = e.sample(&Inputs { audio_bass: 1.0, audio_level: 1.0, ..Default::default() }, 0.5);
        assert!(loud.r > 200);
    }
    #[test]
    fn hash_matches_ui_values() {
        // app.js has the same function; these values were checked against it,
        // so previews match the real lights.
        assert_eq!(hash(1, 2), 0.469_655_8);
        assert_eq!(hash(7, 7), 0.849_244_9);
        assert_eq!(hash(u32::MAX, 3), 0.804_364_7);
        assert_eq!(hash(123_456, 99), 0.626_751_8);
    }

    #[test]
    fn every_effect_stays_in_range_and_moves() {
        for k in EffectKind::ALL {
            let e = Effect { kind: k, brightness: 1.0, ..Default::default() };
            for step in 0..40 {
                let inp = Inputs { t: step as f32 * 0.37, audio_level: 0.6, audio_bass: 0.7, cpu_temp_c: Some(60.0) };
                for p in 0..20 {
                    let _ = e.sample(&inp, p as f32 / 19.0);
                }
            }
        }
        for k in [EffectKind::Matrix, EffectKind::Fire, EffectKind::Aurora, EffectKind::Meteor, EffectKind::Scanner, EffectKind::Ocean, EffectKind::Heartbeat] {
            let e = Effect { kind: k, brightness: 1.0, ..Default::default() };
            let frames: Vec<Vec<Rgb>> = (0..30)
                .map(|s| (0..24).map(|p| e.sample(&Inputs { t: s as f32 * 0.5, ..Default::default() }, p as f32 / 23.0)).collect())
                .collect();
            assert!(frames.windows(2).any(|w| w[0] != w[1]), "{k:?} never changes");
        }
    }

    #[test]
    fn beat_flash_follows_bass() {
        let e = Effect { kind: EffectKind::BeatFlash, brightness: 1.0, color: Rgb::WHITE, ..Default::default() };
        assert!(e.sample(&Inputs::default(), 0.5).r < 20);
        assert!(e.sample(&Inputs { audio_bass: 1.0, ..Default::default() }, 0.5).r > 240);
    }

    #[test]
    fn old_configs_still_load() {
        let e: Effect = serde_json::from_str(r#"{"kind":"gradient","speed":0.2}"#).unwrap();
        assert_eq!(e.kind, EffectKind::Gradient);
        assert_eq!(e.density, 0.5);
        assert!(!e.rainbow);
    }

    #[test]
    fn custom_effect_reads_the_latest_frame() {
        set_custom_frame(vec![Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)]);
        let e = Effect { kind: EffectKind::Custom, brightness: 1.0, ..Default::default() };
        let i = Inputs::default();
        assert_eq!(e.sample(&i, 0.0), Rgb::new(255, 0, 0));
        assert_eq!(e.sample(&i, 1.0), Rgb::new(0, 0, 255));
        let mid = e.sample(&i, 0.5);
        assert!(mid.r > 60 && mid.b > 60);
    }
}
