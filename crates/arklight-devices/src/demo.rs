//! Pretend devices for `arklight --demo`: try the app, the layout and the
//! effects before anything is wired up. Nothing is sent anywhere.

use crate::{Control, DeviceKind, LightDevice, ZoneInfo};
use anyhow::Result;
use arklight_core::config::ExitBehavior;
use arklight_core::Rgb;

pub struct Demo {
    sim: Option<crate::keyboard::SimKeyboard>,
    key: &'static str,
    name: &'static str,
    kind: DeviceKind,
    control: Control,
    zones: Vec<(&'static str, usize, bool)>,
}

impl LightDevice for Demo {
    fn key(&self) -> String {
        format!("demo:{}", self.key)
    }
    fn name(&self) -> String {
        format!("{} (demo)", self.name)
    }
    fn kind(&self) -> DeviceKind {
        self.kind
    }
    fn control(&self) -> Control {
        self.control
    }
    fn detail(&self) -> String {
        "Pretend device: nothing is sent".into()
    }
    fn zones(&self) -> Vec<ZoneInfo> {
        self.zones
            .iter()
            .map(|(n, leds, resizable)| ZoneInfo {
                key: format!("{}:{}", self.key(), n.to_lowercase().replace(' ', "-")),
                name: n.to_string(),
                leds: *leds,
                resizable: *resizable,
            })
            .collect()
    }
    fn set_zone_leds(&mut self, zone: usize, leds: usize) {
        if let Some(z) = self.zones.get_mut(zone) {
            z.1 = leds;
        }
    }
    fn keyboard(&mut self) -> Option<&mut dyn crate::keyboard::KeyboardOps> {
        self.sim.as_mut().map(|k| k as &mut dyn crate::keyboard::KeyboardOps)
    }
    fn release(&mut self, _how: ExitBehavior, _color: Rgb) -> Result<()> {
        Ok(())
    }
}

/// Set ARKLIGHT_DEMO_NO_KEYBOARD=1 to see how a missing keyboard looks.
fn no_keyboard() -> bool {
    std::env::var_os("ARKLIGHT_DEMO_NO_KEYBOARD").is_some()
}

pub fn missing() -> Vec<crate::Missing> {
    if !no_keyboard() {
        return Vec::new();
    }
    vec![crate::Missing {
        name: "Attack Shark R85 HE".into(),
        kind: DeviceKind::Keyboard,
        reason: "Not found. Plug the keyboard in with its USB cable. The 2.4 GHz receiver and Bluetooth don't carry the lighting controls.".into(),
    }]
}

pub fn devices() -> Vec<Box<dyn LightDevice>> {
    let mut v: Vec<Box<dyn LightDevice>> = vec![
        Box::new(Demo {
            sim: None,
            key: "aura",
            name: "ASUS Aura (motherboard)",
            kind: DeviceKind::Motherboard,
            control: Control::Stream,
            zones: vec![("Onboard LEDs", 6, false), ("ARGB header 1", 24, true), ("ARGB header 2", 30, true)],
        }),
        Box::new(Demo {
            sim: None,
            key: "wled",
            name: "Coolmoon fans (WLED)",
            kind: DeviceKind::Network,
            control: Control::Stream,
            zones: vec![("All LEDs", 48, false)],
        }),
        Box::new(Demo {
            sim: None,
            key: "nzxt",
            name: "NZXT RGB & Fan Controller",
            kind: DeviceKind::Nzxt,
            control: Control::Stream,
            zones: vec![("3× F120 RGB Duo", 60, false)],
        }),
        Box::new(Demo {
            sim: Some(crate::keyboard::SimKeyboard::default()),
            key: "kbd",
            name: "Attack Shark R85 HE",
            kind: DeviceKind::Keyboard,
            control: Control::Hardware,
            zones: vec![("Keys", 0, false), ("Side light", 0, false)],
        }),
    ];
    if no_keyboard() {
        v.retain(|d| d.kind() != DeviceKind::Keyboard);
    }
    v
}
