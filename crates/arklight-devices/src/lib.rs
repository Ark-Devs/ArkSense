//! arklight-devices: the driver API and the list of drivers.
//!
//! The drivers themselves live in the repository's `drivers/` folder, one folder
//! each (`drivers/<id>/driver.toml` + `drivers/<id>/src/mod.rs`). `build.rs`
//! finds them, checks that no two clash, and builds them in as
//! `arklight_devices::drivers::<id_with_underscores>`. See `drivers/README.md`.
//!
//! This crate holds what every driver shares: the [`LightDevice`] and
//! [`driver::DisplayDevice`] traits, the keyboard page's [`keyboard::KeyboardOps`],
//! and the demo devices.

use anyhow::Result;
use arklight_core::config::ExitBehavior;
use arklight_core::hardware::HwLighting;
use arklight_core::Rgb;
use std::collections::BTreeMap;

pub use hidapi;
pub mod demo;
pub mod driver;
pub mod keyboard;

include!(concat!(env!("OUT_DIR"), "/registry.rs"));

// Short names the app has always used.
pub use drivers::asus_aura_usb as aura;
pub use drivers::attack_shark_r1 as sharkmouse;
pub use drivers::nzxt_rgb_controller as nzxt;
pub use drivers::openrgb;
pub use drivers::royuan_keyboard as royuan;
pub use drivers::wled;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum DeviceKind {
    Motherboard,
    Keyboard,
    Network,
    /// Anything OpenRGB found: RAM, GPU, cooler, mouse, other boards.
    OpenRgb,
    /// NZXT RGB controllers and the fans on them.
    Nzxt,
    /// A mouse's own light (Attack Shark X11).
    Mouse,
}

impl DeviceKind {
    pub fn label(self) -> &'static str {
        match self {
            DeviceKind::Motherboard => "Motherboard",
            DeviceKind::Keyboard => "Keyboard",
            DeviceKind::Network => "WLED",
            DeviceKind::OpenRgb => "OpenRGB",
            DeviceKind::Nzxt => "NZXT",
            DeviceKind::Mouse => "Mouse",
        }
    }
}

/// How the engine drives a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Control {
    /// Gets a fresh frame every tick.
    Stream,
    /// Runs its own built-in effect; gets a new one only when the scene changes.
    Hardware,
}

#[derive(Debug, Clone)]
pub struct ZoneInfo {
    /// Stable id used as the settings key.
    pub key: String,
    pub name: String,
    pub leds: usize,
    /// The LED count can't be read from the hardware; the user sets it.
    pub resizable: bool,
}

pub trait LightDevice: Send {
    /// Stable id, e.g. "aura:0b05:18f3".
    fn key(&self) -> String;
    fn name(&self) -> String;
    fn kind(&self) -> DeviceKind;
    fn control(&self) -> Control;
    /// One line for the UI: firmware, IP address, LED counts.
    fn detail(&self) -> String;
    /// Where the device is plugged in, when known (OpenRGB gives a HID path).
    /// Used to match USB devices to the app that drives them.
    fn location(&self) -> Option<String> {
        None
    }
    fn zones(&self) -> Vec<ZoneInfo>;
    /// Devices that fall back to their own lighting unless they keep hearing from us
    /// (WLED leaves realtime mode after a few seconds) get the same frame again this
    /// often. Everything else is only written when the colours change.
    fn keepalive(&self) -> Option<std::time::Duration> {
        None
    }
    /// For resizable zones.
    fn set_zone_leds(&mut self, _zone: usize, _leds: usize) {}
    /// One colour slice per zone, same order as `zones()`.
    fn push_frame(&mut self, _zones: &[Vec<Rgb>]) -> Result<()> {
        Ok(())
    }
    fn apply_hardware(&mut self, _hw: &HwLighting) -> Result<()> {
        Ok(())
    }
    /// The Keyboard page's controls, for devices that have them.
    fn keyboard(&mut self) -> Option<&mut dyn keyboard::KeyboardOps> {
        None
    }
    /// Keyboards with an edge strip: drive it too or leave it alone.
    fn set_side_light(&mut self, _on: bool) {}
    /// Give the edge strip (the R85 HE's top light bar) its own look instead
    /// of following the scene. `None` follows the scene.
    fn set_side_look(&mut self, _look: Option<arklight_core::config::LightBar>) {}
    /// Called once on exit.
    fn release(&mut self, how: ExitBehavior, color: Rgb) -> Result<()>;
}

/// A device ArkSense looks for that isn't there, with the reason in words.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Missing {
    pub name: String,
    pub kind: DeviceKind,
    pub reason: String,
}

pub struct UsbScan {
    pub found: Vec<Box<dyn LightDevice>>,
    pub notes: Vec<String>,
    pub missing: Vec<Missing>,
}

static NULL: serde_json::Value = serde_json::Value::Null;

/// Every supported lighting device that is plugged in, from every driver with a
/// `lights` hook. `settings` is the settings file's `drivers` table; each driver
/// only sees its own entry.
pub fn discover_usb(settings: &BTreeMap<String, serde_json::Value>) -> UsbScan {
    let mut scan = UsbScan { found: Vec::new(), notes: Vec::new(), missing: Vec::new() };
    let api = match hidapi::HidApi::new() {
        Ok(a) => a,
        Err(e) => {
            scan.notes.push(format!("USB device list unavailable: {e}"));
            return scan;
        }
    };
    for d in REGISTRY {
        let Some(probe) = (d.hooks)().lights else { continue };
        let ctx = driver::ProbeCtx { hid: Some(&api), settings: settings.get(d.id).unwrap_or(&NULL), demo: false };
        let p = probe(&ctx);
        for dev in p.found {
            let key = dev.key();
            if d.owns_key(&key) {
                scan.found.push(dev);
            } else {
                scan.notes.push(format!("{}: device key {key:?} doesn't start with \"{}:\", so it was left out", d.id, d.key_prefix));
            }
        }
        scan.notes.extend(p.notes);
        scan.missing.extend(p.missing);
    }
    scan
}

pub struct DisplayScan {
    pub found: Vec<Box<dyn driver::DisplayDevice>>,
    pub notes: Vec<String>,
}

/// Every screen any driver can find.
pub fn discover_displays(settings: &BTreeMap<String, serde_json::Value>, demo: bool) -> DisplayScan {
    let mut scan = DisplayScan { found: Vec::new(), notes: Vec::new() };
    let api = if demo { None } else { hidapi::HidApi::new().ok() };
    for d in REGISTRY {
        let Some(probe) = (d.hooks)().displays else { continue };
        let ctx = driver::ProbeCtx { hid: api.as_ref(), settings: settings.get(d.id).unwrap_or(&NULL), demo };
        let p = probe(&ctx);
        for dev in p.found {
            let key = dev.key();
            if d.owns_key(&key) && !scan.found.iter().any(|x| x.key() == key) {
                scan.found.push(dev);
            } else {
                scan.notes.push(format!("{}: screen key {key:?} isn't unique or doesn't start with \"{}:\", so it was left out", d.id, d.key_prefix));
            }
        }
        scan.notes.extend(p.notes);
    }
    scan
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_is_sound() {
        assert!(REGISTRY.len() >= 6);
        let mut ids: Vec<_> = REGISTRY.iter().map(|d| d.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), REGISTRY.len());
        let mut prefixes: Vec<_> = REGISTRY.iter().map(|d| d.key_prefix).collect();
        prefixes.sort();
        prefixes.dedup();
        assert_eq!(prefixes.len(), REGISTRY.len());
        for d in REGISTRY {
            if d.status == driver::Status::Stub {
                assert!(!d.stub_reason.is_empty(), "{} needs a stub_reason", d.id);
            }
        }
        assert!(driver::by_id("asus-aura-usb").unwrap().owns_key("aura:0b05:18f3"));
        assert!(!driver::by_id("asus-aura-usb").unwrap().owns_key("aurax:1"));
        assert_eq!(driver::owner_of("kbd:r85he").unwrap().id, "royuan-keyboard");
    }
}
