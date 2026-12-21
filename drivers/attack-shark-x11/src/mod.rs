//! Attack Shark X11 mouse light.
//!
//! Protocol facts from HarukaYamamoto0/attack-shark-x11-driver (MIT,
//! <https://github.com/HarukaYamamoto0/attack-shark-x11-driver>), docs/protocols.
//! Written again here from those docs, no code copied.
//!
//! * USB 1D57:FA55 on the cable. The 2.4 GHz receiver is 1D57:FA60, the same
//!   id as the Attack Shark R1's receiver, so it can't tell the two mice apart;
//!   this driver only uses the cable.
//! * Settings are feature reports on interface 2, the "command" collection
//!   (usage page 0x0B).
//! * Report 0x05, "user preferences": 13 bytes on the cable,
//!   `[0x05, 0x0F, profile, mode<<4, deep_hi|speed, deep_lo|brightness, R, G, B,
//!   sleep, key_response, sum_hi, sum_lo]`, sum of bytes 3..=10, big endian.
//!   Modes 0 off, 1 static, 2 breathing, 3 neon, 4 colour breathing. Speed 1..5,
//!   brightness 1..8.
//! * The same report also holds the sleep timers and the click response time,
//!   so this driver reads it first and changes only the light. Reading needs a
//!   one-time permission: set report `[0xA0, 0x05, 0x0F, 0, profile, 0, 0, 0]`,
//!   get report 0xA0 (byte 1 = 1 when granted), then get report 0x05.
//! * If that read fails, nothing is written, so the mouse's sleep and click
//!   settings are never replaced with guesses.
//! * Report 0x10 puts the mouse in its bootloader and is never sent.

use crate::{Control, DeviceKind, LightDevice, ZoneInfo};
use anyhow::{bail, Context, Result};
use arklight_core::config::ExitBehavior;
use arklight_core::hardware::{HwLighting, HwMode};
use arklight_core::Rgb;
use std::time::{Duration, Instant};

pub const VID: u16 = 0x1d57;
pub const PID_WIRED: u16 = 0xfa55;
const CONFIG_INTERFACE: i32 = 2;
const COMMAND_PAGE: u16 = 0x0b;
pub const REPORT_PREFS: u8 = 0x05;
const REPORT_PERMISSION: u8 = 0xa0;
const PREFS_READ_LEN: u8 = 0x0f;
const MIN_GAP: Duration = Duration::from_millis(120);

/// Report 0x05 as the mouse holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prefs {
    pub profile: u8,
    pub mode: u8,
    /// 1..=5.
    pub speed: u8,
    /// 1..=8.
    pub brightness: u8,
    pub deep_sleep_min: u8,
    pub rgb: Rgb,
    pub sleep: u8,
    pub key_response: u8,
}

impl Prefs {
    pub fn from_report(r: &[u8]) -> Option<Prefs> {
        if r.len() < 13 || r[0] != REPORT_PREFS {
            return None;
        }
        let sum: u16 = r[3..=10].iter().map(|&b| b as u16).sum();
        if u16::from_be_bytes([r[11], r[12]]) != sum {
            return None;
        }
        Some(Prefs {
            profile: r[2].max(1),
            mode: r[3] >> 4,
            speed: r[4] & 0x0f,
            brightness: r[5] & 0x0f,
            deep_sleep_min: (r[4] & 0xf0) | (r[5] >> 4),
            rgb: Rgb::new(r[6], r[7], r[8]),
            sleep: r[9],
            key_response: r[10],
        })
    }

    /// The 13-byte cable report.
    pub fn to_report(&self) -> [u8; 13] {
        let mut p = [0u8; 13];
        p[0] = REPORT_PREFS;
        p[1] = 0x0f;
        p[2] = self.profile;
        p[3] = (self.mode & 0x0f) << 4;
        p[4] = (self.deep_sleep_min & 0xf0) | self.speed.clamp(1, 5);
        p[5] = ((self.deep_sleep_min & 0x0f) << 4) | self.brightness.clamp(1, 8);
        p[6] = self.rgb.r;
        p[7] = self.rgb.g;
        p[8] = self.rgb.b;
        p[9] = self.sleep;
        p[10] = self.key_response;
        let sum: u16 = p[3..=10].iter().map(|&b| b as u16).sum();
        p[11..13].copy_from_slice(&sum.to_be_bytes());
        p
    }
}

/// `base` changed to show `hw`; sleep and click settings stay as they were.
pub fn prefs_for(base: &Prefs, hw: &HwLighting) -> Prefs {
    let mode = match hw.mode {
        HwMode::Off => 0,
        HwMode::Static => 1,
        HwMode::Breathing if hw.rainbow => 4,
        HwMode::Breathing => 2,
        HwMode::Spectrum | HwMode::Wave => 3,
    };
    // Scene brightness 0..4 onto the mouse's 1..8.
    let brightness = [1, 2, 4, 6, 8][hw.brightness.min(4) as usize];
    Prefs { mode, speed: hw.speed.min(4) + 1, brightness, rgb: hw.color, ..*base }
}

pub fn permission_request(report: u8, len: u8, param: u8) -> [u8; 8] {
    [REPORT_PERMISSION, report, len, 0, param, 0, 0, 0]
}

pub struct Mouse {
    dev: hidapi::HidDevice,
    path: String,
    original: Prefs,
    current: Prefs,
    last_write: Option<Instant>,
}

fn read_prefs(dev: &hidapi::HidDevice, profile: u8) -> Result<Prefs> {
    dev.send_feature_report(&permission_request(REPORT_PREFS, PREFS_READ_LEN, profile)).context("read request")?;
    std::thread::sleep(Duration::from_millis(250));
    let mut perm = [0u8; 8];
    perm[0] = REPORT_PERMISSION;
    let n = dev.get_feature_report(&mut perm).context("read permission")?;
    if n < 2 || perm[1] != 1 {
        bail!("the mouse didn't allow reading its settings");
    }
    let mut buf = [0u8; 15];
    buf[0] = REPORT_PREFS;
    let n = dev.get_feature_report(&mut buf).context("settings read")?;
    Prefs::from_report(&buf[..n.min(15)]).context("the mouse's settings reply didn't add up")
}

impl Mouse {
    fn write(&mut self, p: &Prefs) -> Result<()> {
        if let Some(t) = self.last_write {
            let since = t.elapsed();
            if since < MIN_GAP {
                std::thread::sleep(MIN_GAP - since);
            }
        }
        self.dev.send_feature_report(&p.to_report()).context("mouse write")?;
        self.last_write = Some(Instant::now());
        self.current = *p;
        Ok(())
    }
}

impl LightDevice for Mouse {
    fn key(&self) -> String {
        "sharkx11:fa55".into()
    }
    fn name(&self) -> String {
        "Attack Shark X11".into()
    }
    fn kind(&self) -> DeviceKind {
        DeviceKind::Mouse
    }
    fn control(&self) -> Control {
        Control::Hardware
    }
    fn detail(&self) -> String {
        "USB cable, built-in effects. Sleep and click settings are kept as they were".into()
    }
    fn location(&self) -> Option<String> {
        Some(self.path.clone())
    }
    fn zones(&self) -> Vec<ZoneInfo> {
        vec![ZoneInfo { key: "sharkx11:fa55:light".into(), name: "Light".into(), leds: 0, resizable: false }]
    }
    fn apply_hardware(&mut self, hw: &HwLighting) -> Result<()> {
        let p = prefs_for(&self.current, hw);
        self.write(&p)
    }
    fn release(&mut self, how: ExitBehavior, color: Rgb) -> Result<()> {
        match how {
            ExitBehavior::HardwareRainbow => {
                let o = self.original;
                self.write(&o)
            }
            ExitBehavior::KeepColor => self.apply_hardware(&HwLighting { mode: HwMode::Static, color, rainbow: false, speed: 2, brightness: 4 }),
            ExitBehavior::Off => self.apply_hardware(&HwLighting { mode: HwMode::Off, color: Rgb::BLACK, rainbow: false, speed: 2, brightness: 1 }),
        }
    }
}

/// The X11 on the cable, or the reason it couldn't be used.
pub fn open(api: &hidapi::HidApi) -> Result<Option<Mouse>> {
    let mut cands: Vec<&hidapi::DeviceInfo> = api
        .device_list()
        .filter(|d| d.vendor_id() == VID && d.product_id() == PID_WIRED && d.interface_number() == CONFIG_INTERFACE)
        .collect();
    if cands.is_empty() {
        return Ok(None);
    }
    // The command collection first, then the rest of interface 2.
    cands.sort_by_key(|d| (d.usage_page() != COMMAND_PAGE) as u8);
    let mut tried = Vec::new();
    for info in cands {
        let dev = match info.open_device(api) {
            Ok(d) => d,
            Err(e) => {
                tried.push(format!("usage page {:04x}: {e}", info.usage_page()));
                continue;
            }
        };
        match read_prefs(&dev, 1) {
            Ok(p) => {
                return Ok(Some(Mouse { dev, path: info.path().to_string_lossy().into_owned(), original: p, current: p, last_write: None }));
            }
            Err(e) => tried.push(format!("usage page {:04x}: {e:#}", info.usage_page())),
        }
    }
    log::warn!("Attack Shark X11: {}", tried.join("; "));
    bail!("Found on the cable, but it didn't share its current settings, so ArkSense left its light alone rather than risk changing its sleep and click settings. Close the Attack Shark app and press Rescan. Details are in arksense.log.")
}

/// The driver's entry points (see drivers/README.md).
pub fn hooks() -> crate::driver::Hooks {
    crate::driver::Hooks { lights: Some(probe), ..Default::default() }
}

fn probe(ctx: &crate::driver::ProbeCtx) -> crate::driver::Probe<Box<dyn LightDevice>> {
    let mut p = crate::driver::Probe::default();
    let Some(api) = ctx.hid else { return p };
    match open(api) {
        Ok(Some(m)) => p.found.push(Box::new(m)),
        Ok(None) => {}
        Err(e) => p.missing.push(crate::Missing { name: "Attack Shark X11".into(), kind: DeviceKind::Mouse, reason: format!("{e:#}") }),
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_matches_the_documented_example() {
        // docs example: mode off, deep sleep/speed 0x03, 0xA8, green, sleep 1, response 4 -> 01 AF.
        let r = [0x05, 0x0f, 0x01, 0x00, 0x03, 0xa8, 0x00, 0xff, 0x00, 0x01, 0x04, 0x01, 0xaf];
        let p = Prefs::from_report(&r).unwrap();
        assert_eq!((p.mode, p.speed, p.brightness, p.deep_sleep_min), (0, 3, 8, 10));
        assert_eq!(p.to_report(), r);
    }

    #[test]
    fn bad_checksum_is_refused() {
        let r = [0x05, 0x0f, 0x01, 0x00, 0x03, 0xa8, 0x00, 0xff, 0x00, 0x01, 0x04, 0x01, 0xb0];
        assert!(Prefs::from_report(&r).is_none());
    }

    #[test]
    fn scene_changes_only_the_light() {
        let base = Prefs::from_report(&[0x05, 0x0f, 0x01, 0x00, 0x13, 0xe8, 0, 0, 0, 0x14, 0x05, 0x01, 0x14]).unwrap();
        let hw = HwLighting { mode: HwMode::Breathing, color: Rgb::new(200, 10, 20), rainbow: false, speed: 4, brightness: 2 };
        let p = prefs_for(&base, &hw);
        assert_eq!((p.mode, p.speed, p.brightness, p.rgb), (2, 5, 4, Rgb::new(200, 10, 20)));
        assert_eq!((p.deep_sleep_min, p.sleep, p.key_response, p.profile), (base.deep_sleep_min, 0x14, 0x05, 1));
        let r = p.to_report();
        assert_eq!(r[3], 0x20);
        assert_eq!(Prefs::from_report(&r), Some(p));
    }

    #[test]
    fn permission_request_layout() {
        assert_eq!(permission_request(0x05, 0x0f, 1), [0xa0, 0x05, 0x0f, 0, 1, 0, 0, 0]);
    }
}
