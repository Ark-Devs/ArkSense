//! fanctl-core: everything that does not touch hardware.
//!
//! * [`curve`]   – temperature → duty curves with interpolation.
//! * [`config`]  – the TOML config file.
//! * [`engine`]  – the control loop logic (hysteresis, smoothing, safety rules).
//! * [`hw`]      – the trait a hardware backend implements, plus a mock backend.
//! * [`state`]   – the "saved BIOS settings" file used to undo our changes after a crash.

pub mod config;
pub mod curve;
pub mod engine;
pub mod hw;
pub mod state;

/// Convert a duty percentage (0–100) to the chip's 0–255 PWM value.
pub fn percent_to_pwm(percent: f32) -> u8 {
    let p = percent.clamp(0.0, 100.0);
    (p * 255.0 / 100.0).round() as u8
}

/// Convert the chip's 0–255 PWM value to a duty percentage.
pub fn pwm_to_percent(pwm: u8) -> f32 {
    pwm as f32 * 100.0 / 255.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pwm_roundtrip() {
        assert_eq!(percent_to_pwm(0.0), 0);
        assert_eq!(percent_to_pwm(100.0), 255);
        assert_eq!(percent_to_pwm(150.0), 255);
        assert_eq!(percent_to_pwm(-5.0), 0);
        assert!((pwm_to_percent(percent_to_pwm(40.0)) - 40.0).abs() < 0.5);
    }
}
