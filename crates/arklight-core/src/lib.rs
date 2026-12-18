//! arklight-core: everything that does not touch hardware or the OS.
//!
//! * [`color`]    – RGB/HSV helpers.
//! * [`effect`]   – effects, rendered along one shared sync line.
//! * [`hardware`] – picks a device's built-in effect when it can't be streamed to.
//! * [`config`]   – the settings file.
//! * [`display`]  – what screens show (clock, sensors, text, the scene) and OLED burn-in care.

pub mod color;
pub mod config;
pub mod display;
pub mod effect;
pub mod game;
pub mod hardware;

pub use color::Rgb;
pub use effect::{Effect, EffectKind, Inputs};
