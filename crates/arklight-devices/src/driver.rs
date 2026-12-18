//! The driver API: what a folder under `drivers/` hands to ArkSense.
//!
//! A driver's `src/mod.rs` must have `pub fn hooks() -> crate::driver::Hooks`.
//! Fill in the hooks it supports and leave the rest as `None`:
//!
//! ```ignore
//! pub fn hooks() -> crate::driver::Hooks {
//!     crate::driver::Hooks { lights: Some(probe_lights), ..Default::default() }
//! }
//! ```
//!
//! See `drivers/README.md` for the whole guide.

use crate::{LightDevice, Missing};
use anyhow::Result;
use arklight_core::display::Frame;

/// How far a driver has got. Shown on the Displays page and in the hardware scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Status {
    /// Has run on real hardware (`tested_on` says which).
    Working,
    /// Written from a public protocol, but nobody has run it on the hardware yet.
    Untested,
    /// Runs, but parts are guesses.
    Experimental,
    /// Only finds the device. It can't drive it yet (`stub_reason` says why).
    Stub,
}

/// One driver folder, as built into ArkSense. Generated from `driver.toml`.
pub struct DriverEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub authors: &'static [&'static str],
    pub status: Status,
    pub tested_on: &'static str,
    pub stub_reason: &'static str,
    pub provides: &'static [&'static str],
    /// Every device and display key this driver makes starts with `<key_prefix>:`.
    pub key_prefix: &'static str,
    /// USB vendor:product ids this driver owns. No other driver may claim them.
    pub usb: &'static [(u16, u16)],
    /// Fixed screen size (width, height, round), for display drivers.
    pub screen: Option<(u32, u32, bool)>,
    pub hooks: fn() -> Hooks,
}

impl DriverEntry {
    /// True when `key` belongs to this driver.
    pub fn owns_key(&self, key: &str) -> bool {
        key.strip_prefix(self.key_prefix).is_some_and(|rest| rest.starts_with(':'))
    }
}

/// What ArkSense hands a driver when it looks for hardware.
pub struct ProbeCtx<'a> {
    /// The USB HID device list. `None` when it couldn't be read.
    pub hid: Option<&'a hidapi::HidApi>,
    /// This driver's own settings from the settings file (`drivers.<id>`), or
    /// `Null` when there are none. Each driver only ever sees its own.
    pub settings: &'a serde_json::Value,
    /// Demo mode: no real hardware is touched.
    pub demo: bool,
}

/// What a driver found.
pub struct Probe<T> {
    pub found: Vec<T>,
    /// Problems worth showing on the hardware scan, in plain words.
    pub notes: Vec<String>,
    /// Devices it looked for that aren't there.
    pub missing: Vec<Missing>,
}

impl<T> Default for Probe<T> {
    fn default() -> Self {
        Probe { found: Vec::new(), notes: Vec::new(), missing: Vec::new() }
    }
}

pub type LightProbe = fn(&ProbeCtx) -> Probe<Box<dyn LightDevice>>;
pub type DisplayProbe = fn(&ProbeCtx) -> Probe<Box<dyn DisplayDevice>>;

/// The entry points a driver offers.
#[derive(Default)]
pub struct Hooks {
    /// Finds lighting devices (USB ones). Network and bridge drivers (WLED,
    /// OpenRGB) are opened from their settings instead and leave this empty.
    pub lights: Option<LightProbe>,
    /// Finds screens: pump LCDs, motherboard OLEDs, LED matrices.
    pub displays: Option<DisplayProbe>,
}

/// What a screen is like.
#[derive(Debug, Clone, serde::Serialize)]
pub struct DisplayInfo {
    pub width: u32,
    pub height: u32,
    /// Round screens (most pump LCDs) only show the circle inside the square.
    pub round: bool,
    /// OLED panels can burn in, so ArkSense turns on burn-in care by default.
    pub oled: bool,
    /// Frames per second the link can take.
    pub max_fps: f32,
    pub status: Status,
    /// Shown under the screen's name, e.g. "WLED 0.15 at 192.168.1.40".
    pub detail: String,
    /// The screen draws its own text from a label and a value (some LiveDash
    /// OLEDs); ArkSense calls `push_text` instead of `push`.
    #[serde(default)]
    pub text_only: bool,
}

/// A screen ArkSense can draw on.
pub trait DisplayDevice: Send {
    /// Stable id. Must start with the driver's `key_prefix` and a colon.
    fn key(&self) -> String;
    fn name(&self) -> String;
    fn info(&self) -> DisplayInfo;
    /// Show one frame. `frame` is always `info().width` x `info().height`.
    fn push(&mut self, frame: &Frame) -> Result<()>;
    /// For `text_only` screens: a short label and a value, drawn by the screen.
    fn push_text(&mut self, _label: &str, _value: &str) -> Result<()> {
        Ok(())
    }
    /// 0..100. Screens without a brightness control get dimmed frames instead.
    fn set_brightness(&mut self, _percent: u8) -> Result<()> {
        Ok(())
    }
    /// Called once on exit: hand the screen back to its own firmware if it can.
    fn release(&mut self) -> Result<()> {
        Ok(())
    }
}

/// A driver that only knows a device exists, for the Displays page.
pub struct StubDisplay {
    pub key: String,
    pub name: String,
    pub info: DisplayInfo,
}

impl DisplayDevice for StubDisplay {
    fn key(&self) -> String {
        self.key.clone()
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn info(&self) -> DisplayInfo {
        self.info.clone()
    }
    fn push(&mut self, _frame: &Frame) -> Result<()> {
        Ok(())
    }
}

/// Looks a driver up by id.
pub fn by_id(id: &str) -> Option<&'static DriverEntry> {
    crate::REGISTRY.iter().find(|d| d.id == id)
}

/// The driver that owns a device or display key.
pub fn owner_of(key: &str) -> Option<&'static DriverEntry> {
    crate::REGISTRY.iter().find(|d| d.owns_key(key))
}
