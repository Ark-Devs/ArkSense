//! Music-reactive input: listens to what Windows is playing (WASAPI loopback,
//! through cpal) and turns it into two numbers, loudness and bass.
//!
//! Capture only runs while the Music effect is selected, so it costs nothing
//! the rest of the time.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

#[derive(Default)]
pub struct AudioLevels {
    level: AtomicU32,
    bass: AtomicU32,
    wanted: AtomicBool,
    /// Set by the capture thread when it can't open the output device.
    pub failed: AtomicBool,
}

impl AudioLevels {
    pub fn get(&self) -> (f32, f32) {
        (f32::from_bits(self.level.load(Ordering::Relaxed)), f32::from_bits(self.bass.load(Ordering::Relaxed)))
    }
    fn put(&self, level: f32, bass: f32) {
        self.level.store(level.to_bits(), Ordering::Relaxed);
        self.bass.store(bass.to_bits(), Ordering::Relaxed);
    }
    pub fn set_wanted(&self, on: bool) {
        self.wanted.store(on, Ordering::Relaxed);
    }
    pub fn wanted(&self) -> bool {
        self.wanted.load(Ordering::Relaxed)
    }
}

/// Turns raw samples into smoothed, self-levelling loudness and bass.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Analyzer {
    lp: f32,
    lp_k: f32,
    level: f32,
    bass: f32,
    peak_level: f32,
    peak_bass: f32,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Analyzer {
    pub fn new(sample_rate: f32) -> Self {
        // One-pole low-pass at ~150 Hz for the bass band.
        let lp_k = 1.0 - (-2.0 * std::f32::consts::PI * 150.0 / sample_rate.max(1.0)).exp();
        Analyzer { lp: 0.0, lp_k, level: 0.0, bass: 0.0, peak_level: 0.05, peak_bass: 0.05 }
    }

    /// Feed one block of mono samples; returns (level, bass), each 0..1.
    pub fn feed(&mut self, samples: impl Iterator<Item = f32>) -> (f32, f32) {
        let (mut sum, mut sum_b, mut n) = (0.0f32, 0.0f32, 0u32);
        for x in samples {
            self.lp += self.lp_k * (x - self.lp);
            sum += x * x;
            sum_b += self.lp * self.lp;
            n += 1;
        }
        if n == 0 {
            return (self.level, self.bass);
        }
        let rms = (sum / n as f32).sqrt();
        let rms_b = (sum_b / n as f32).sqrt();
        // Auto gain: remember recent peaks, let them fall slowly.
        self.peak_level = (self.peak_level * 0.998).max(rms).max(0.02);
        self.peak_bass = (self.peak_bass * 0.998).max(rms_b).max(0.02);
        let tl = (rms / self.peak_level).clamp(0.0, 1.0);
        let tb = (rms_b / self.peak_bass).clamp(0.0, 1.0);
        // Fast attack, slower release.
        let ease = |cur: f32, tgt: f32| if tgt > cur { cur + (tgt - cur) * 0.6 } else { cur + (tgt - cur) * 0.12 };
        self.level = ease(self.level, tl);
        self.bass = ease(self.bass, tb * tb);
        (self.level, self.bass)
    }
}

pub fn spawn(levels: Arc<AudioLevels>) {
    std::thread::Builder::new()
        .name("arklight-audio".into())
        .spawn(move || imp::run(levels))
        .expect("audio thread");
}

#[cfg(windows)]
mod imp {
    use super::*;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::sync::Mutex;
    use std::time::Duration;

    pub fn run(levels: Arc<AudioLevels>) {
        loop {
            while !levels.wanted() {
                levels.put(0.0, 0.0);
                std::thread::sleep(Duration::from_millis(250));
            }
            if let Err(e) = capture(&levels) {
                log::warn!("audio capture: {e:#}");
                levels.failed.store(true, Ordering::Relaxed);
                std::thread::sleep(Duration::from_secs(5));
            }
        }
    }

    fn capture(levels: &Arc<AudioLevels>) -> anyhow::Result<()> {
        let host = cpal::default_host();
        // On WASAPI, an input stream on an *output* device captures what it plays.
        let dev = host.default_output_device().ok_or_else(|| anyhow::anyhow!("no output device"))?;
        let cfg = dev.default_output_config()?;
        let channels = cfg.channels() as usize;
        let analyzer = Arc::new(Mutex::new(Analyzer::new(cfg.sample_rate().0 as f32)));
        let lv = levels.clone();
        let an = analyzer.clone();
        let err = |e| log::warn!("audio stream: {e}");
        let stream = match cfg.sample_format() {
            cpal::SampleFormat::F32 => dev.build_input_stream(
                &cfg.into(),
                move |data: &[f32], _| {
                    let mono = data.chunks(channels.max(1)).map(|f| f.iter().sum::<f32>() / f.len() as f32);
                    let (l, b) = an.lock().unwrap_or_else(|e| e.into_inner()).feed(mono);
                    lv.put(l, b);
                },
                err,
                None,
            )?,
            cpal::SampleFormat::I16 => dev.build_input_stream(
                &cfg.into(),
                move |data: &[i16], _| {
                    let mono = data
                        .chunks(channels.max(1))
                        .map(|f| f.iter().map(|&s| s as f32 / 32768.0).sum::<f32>() / f.len() as f32);
                    let (l, b) = an.lock().unwrap_or_else(|e| e.into_inner()).feed(mono);
                    lv.put(l, b);
                },
                err,
                None,
            )?,
            other => anyhow::bail!("unsupported sample format {other:?}"),
        };
        stream.play()?;
        levels.failed.store(false, Ordering::Relaxed);
        while levels.wanted() {
            std::thread::sleep(Duration::from_millis(200));
        }
        drop(stream);
        levels.put(0.0, 0.0);
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn run(levels: Arc<AudioLevels>) {
        // No loopback capture outside Windows: a slow fake beat for previews.
        let start = std::time::Instant::now();
        loop {
            if levels.wanted() {
                let t = start.elapsed().as_secs_f32();
                let beat = ((t * 2.0).fract() - 1.0).abs().powf(3.0);
                levels.put(0.4 + 0.3 * beat, beat);
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_stays_low_and_bass_registers() {
        let mut a = Analyzer::new(48000.0);
        let (l, b) = a.feed(std::iter::repeat(0.0).take(1024));
        assert!(l < 0.01 && b < 0.01);
        // 50 Hz sine, loud.
        for _ in 0..20 {
            a.feed((0..1024).map(|i| (i as f32 * 2.0 * std::f32::consts::PI * 50.0 / 48000.0).sin() * 0.8));
        }
        let (l, b) = a.get_last();
        assert!(l > 0.5, "level {l}");
        assert!(b > 0.3, "bass {b}");
    }

    impl Analyzer {
        fn get_last(&self) -> (f32, f32) {
            (self.level, self.bass)
        }
    }
}
