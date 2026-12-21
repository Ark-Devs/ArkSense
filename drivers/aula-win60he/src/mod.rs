//! AULA WIN 60 HE MAX keyboard lighting.
//!
//! Protocol facts from two MIT-licensed projects, written again here from the
//! facts, no code copied:
//! * PrimeBuild-pc/aula-win60he-tool (<https://github.com/PrimeBuild-pc/aula-win60he-tool>):
//!   USB 1CA2:1902, vendor collection usage page 0xFFA0 usage 1, the SYNC
//!   packet sent first, and the value ranges (brightness 0..4, speed 0..4,
//!   colour index 0..7 where 7 is rainbow).
//! * The `@sparklinkplayjoy/sdk-keyboard` package that tool uses (MIT): the
//!   "KB2" packet frame and the main lighting command.
//!
//! Every packet is 64 bytes, sent as an output report with report ID 0:
//! `[0x5C, len, cmd, checksum, data...]`, where `data` is `len` bytes and
//! `checksum = (0x35 + 0x5C + len + cmd + data[len-1]) & 0xFF`.
//!
//! Main lighting is command 24 (`KB2_CMD_PRGB`). Its data:
//! `[get_or_set, 0,0,0,0, 7 x (B, G, R, 0xFF), 0,0,0,0, flags, brightness,
//! mode, speed, sleep_delay, static_colour, (dynamic_colour)]` with
//! `get_or_set` 0 to read and 1 to write, `flags` bit 0 on, bit 1 direction,
//! bit 4 "super response". Firmware 1.0.9 and newer add the last byte; this
//! driver reads the keyboard first and sends the length the keyboard used.
//! Modes: 0 static, 1..=20 built-in effects (1 wave, 2 breathing, 5 rainbow),
//! 21 per-key custom (not used here).
//!
//! Only the lighting command is ever sent, and only to 1CA2:1902. Other AULA
//! models may share the vendor ID with a different layout, so they are listed
//! as "seen, not supported" instead of being written to.

use crate::{Control, DeviceKind, LightDevice, ZoneInfo};
use anyhow::{bail, Context, Result};
use arklight_core::config::ExitBehavior;
use arklight_core::hardware::{HwLighting, HwMode};
use arklight_core::Rgb;
use std::time::{Duration, Instant};

pub const VID: u16 = 0x1ca2;
pub const PID_WIN60HE_MAX: u16 = 0x1902;
pub const PIDS: &[u16] = &[PID_WIN60HE_MAX];
const USAGE_PAGES: &[u16] = &[0xffa0, 0xffb0];
const USAGE: u16 = 1;

pub const PACKET: usize = 64;
pub const CMD_SYNC: u8 = 1;
pub const CMD_LIGHT: u8 = 24;
/// Rainbow in place of a palette colour.
pub const RAINBOW_INDEX: u8 = 7;
const MIN_GAP: Duration = Duration::from_millis(20);

/// One framed KB2 packet.
pub fn frame(cmd: u8, data: &[u8]) -> [u8; PACKET] {
    assert!(data.len() + 4 <= PACKET, "KB2 data too long");
    let len = data.len() as u8;
    let mut p = [0u8; PACKET];
    p[0] = 0x5c;
    p[1] = len;
    p[2] = cmd;
    let mut sum: u32 = 0x35 + 0x5c + len as u32 + cmd as u32;
    if len > 0 && len <= 252 {
        sum += *data.last().unwrap_or(&0) as u32;
    }
    p[3] = (sum & 0xff) as u8;
    p[4..4 + data.len()].copy_from_slice(data);
    p
}

/// The packet the configurator sends before anything else.
pub fn sync_packet() -> [u8; PACKET] {
    frame(CMD_SYNC, &[1, 2, 3, 4, 0xff, 0xff])
}

/// The keyboard's main lighting settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Light {
    pub colors: [Rgb; 7],
    pub open: bool,
    pub direction: bool,
    pub super_response: bool,
    pub brightness: u8,
    pub mode: u8,
    pub speed: u8,
    pub sleep_delay: u8,
    pub static_color: u8,
    /// `Some` on firmware that has the extra byte.
    pub dynamic_color: Option<u8>,
}

impl Light {
    fn data(&self, set: bool) -> Vec<u8> {
        let mut d = Vec::with_capacity(44);
        d.push(if set { 1 } else { 0 });
        d.extend_from_slice(&[0, 0, 0, 0]);
        for c in &self.colors {
            d.extend_from_slice(&[c.b, c.g, c.r, 0xff]);
        }
        d.extend_from_slice(&[0, 0, 0, 0]);
        let flags = (self.open as u8) | ((self.direction as u8) << 1) | ((self.super_response as u8) << 4);
        d.extend_from_slice(&[flags, self.brightness.min(4), self.mode.min(21), self.speed.min(4), self.sleep_delay, self.static_color.min(7)]);
        if let Some(x) = self.dynamic_color {
            d.push(x.min(7));
        }
        d
    }

    pub fn set_packet(&self) -> [u8; PACKET] {
        frame(CMD_LIGHT, &self.data(true))
    }

    /// A read request in the same layout (the keyboard ignores the values).
    pub fn get_packet(&self) -> [u8; PACKET] {
        frame(CMD_LIGHT, &self.data(false))
    }

    /// Parse a reply to the lighting command. `r` is the 64 bytes the keyboard
    /// sent, frame header included.
    pub fn from_reply(r: &[u8]) -> Option<Light> {
        if r.len() < 47 || r[2] != CMD_LIGHT {
            return None;
        }
        let len = r[1] as usize;
        if !(43..=60).contains(&len) {
            return None;
        }
        let mut colors = [Rgb::BLACK; 7];
        for (i, c) in colors.iter_mut().enumerate() {
            let o = 9 + i * 4;
            *c = Rgb::new(r[o + 2], r[o + 1], r[o]);
        }
        let flags = r[41];
        Some(Light {
            colors,
            open: flags & 1 != 0,
            direction: flags & 2 != 0,
            super_response: flags & 16 != 0,
            brightness: r[42],
            mode: r[43],
            speed: r[44],
            sleep_delay: r[45],
            static_color: r[46],
            dynamic_color: (len >= 44).then(|| r[47]),
        })
    }

    pub fn default_layout(dynamic: bool) -> Light {
        Light {
            colors: [Rgb::WHITE; 7],
            open: true,
            direction: false,
            super_response: false,
            brightness: 4,
            mode: 0,
            speed: 2,
            sleep_delay: 0,
            static_color: 0,
            dynamic_color: dynamic.then_some(0),
        }
    }
}

/// `base` changed to show `hw`. Palette slot 0 carries the colour; the other
/// slots, sleep delay and super response are kept as the keyboard had them.
pub fn light_for(base: &Light, hw: &HwLighting) -> Light {
    let mut l = base.clone();
    l.colors[0] = hw.color;
    l.speed = hw.speed.min(4);
    l.brightness = hw.brightness.clamp(1, 4);
    let idx = if hw.rainbow { RAINBOW_INDEX } else { 0 };
    match hw.mode {
        HwMode::Off => {
            l.open = false;
            return l;
        }
        HwMode::Static => {
            l.mode = 0;
            l.static_color = idx;
        }
        HwMode::Breathing => {
            l.mode = 2;
            l.static_color = 0;
        }
        HwMode::Spectrum => {
            l.mode = 5;
            l.static_color = 0;
        }
        HwMode::Wave => {
            l.mode = 1;
            l.static_color = 0;
        }
    }
    l.open = true;
    if l.dynamic_color.is_some() {
        l.dynamic_color = Some(if hw.mode == HwMode::Spectrum { RAINBOW_INDEX } else { idx });
    }
    l
}

pub struct Keyboard {
    dev: hidapi::HidDevice,
    path: String,
    original: Light,
    /// What the keyboard has now, as far as we know.
    current: Light,
    last_write: Option<Instant>,
    verified: Option<bool>,
}

impl Keyboard {
    fn pace(&mut self) {
        if let Some(t) = self.last_write {
            let since = t.elapsed();
            if since < MIN_GAP {
                std::thread::sleep(MIN_GAP - since);
            }
        }
        self.last_write = Some(Instant::now());
    }

    fn send(&mut self, p: &[u8; PACKET]) -> Result<()> {
        self.pace();
        write_packet(&self.dev, p)
    }

    fn query(&mut self, p: &[u8; PACKET]) -> Result<Option<[u8; PACKET]>> {
        drain(&self.dev);
        self.send(p)?;
        read_reply(&self.dev, p[2])
    }

    fn write_light(&mut self, l: &Light) -> Result<()> {
        self.send(&l.set_packet())?;
        // Read it back, as the configurator does, to see that the keyboard took it.
        let back = self.query(&self.current.get_packet()).ok().flatten().and_then(|r| Light::from_reply(&r));
        self.verified = Some(back.as_ref().is_some_and(|b| b.mode == l.mode && b.open == l.open && b.colors[0] == l.colors[0]));
        if self.verified == Some(false) {
            log::warn!("AULA WIN 60 HE: wrote {l:?}, keyboard reports {back:?}");
        }
        self.current = l.clone();
        Ok(())
    }
}

fn write_packet(dev: &hidapi::HidDevice, p: &[u8; PACKET]) -> Result<()> {
    let mut wire = [0u8; PACKET + 1]; // report ID 0 first
    wire[1..].copy_from_slice(p);
    dev.write(&wire).context("keyboard write")?;
    Ok(())
}

fn drain(dev: &hidapi::HidDevice) {
    let mut buf = [0u8; PACKET + 1];
    for _ in 0..8 {
        match dev.read_timeout(&mut buf, 0) {
            Ok(n) if n > 0 => continue,
            _ => break,
        }
    }
}

/// The next reply for `cmd`, within about half a second.
fn read_reply(dev: &hidapi::HidDevice, cmd: u8) -> Result<Option<[u8; PACKET]>> {
    let deadline = Instant::now() + Duration::from_millis(500);
    let mut buf = [0u8; PACKET + 1];
    while Instant::now() < deadline {
        let n = dev.read_timeout(&mut buf, 100).context("keyboard read")?;
        if n == 0 {
            continue;
        }
        // Windows may or may not put the report ID in front.
        let body: &[u8] = if n == PACKET + 1 && buf[0] == 0 { &buf[1..n] } else { &buf[..n] };
        let mut out = [0u8; PACKET];
        let k = body.len().min(PACKET);
        out[..k].copy_from_slice(&body[..k]);
        if out[2] == cmd {
            return Ok(Some(out));
        }
    }
    Ok(None)
}

impl LightDevice for Keyboard {
    fn key(&self) -> String {
        format!("aula:{:04x}", PID_WIN60HE_MAX)
    }
    fn name(&self) -> String {
        "AULA WIN 60 HE MAX".into()
    }
    fn kind(&self) -> DeviceKind {
        DeviceKind::Keyboard
    }
    fn control(&self) -> Control {
        Control::Hardware
    }
    fn detail(&self) -> String {
        let check = match self.verified {
            Some(true) => ". The keyboard confirmed the last change",
            Some(false) => ". The keyboard didn't confirm the last change; see arksense.log",
            None => "",
        };
        format!("USB cable, built-in effects{check}")
    }
    fn location(&self) -> Option<String> {
        Some(self.path.clone())
    }
    fn zones(&self) -> Vec<ZoneInfo> {
        vec![ZoneInfo { key: format!("{}:keys", self.key()), name: "Keys".into(), leds: 0, resizable: false }]
    }
    fn apply_hardware(&mut self, hw: &HwLighting) -> Result<()> {
        let l = light_for(&self.current, hw);
        self.write_light(&l)
    }
    fn release(&mut self, how: ExitBehavior, color: Rgb) -> Result<()> {
        match how {
            ExitBehavior::HardwareRainbow => {
                let o = self.original.clone();
                self.write_light(&o)
            }
            ExitBehavior::KeepColor => {
                self.apply_hardware(&HwLighting { mode: HwMode::Static, color, rainbow: false, speed: 2, brightness: 4 })
            }
            ExitBehavior::Off => {
                self.apply_hardware(&HwLighting { mode: HwMode::Off, color: Rgb::BLACK, rainbow: false, speed: 2, brightness: 1 })
            }
        }
    }
}

fn open_one(api: &hidapi::HidApi, info: &hidapi::DeviceInfo) -> Result<Keyboard> {
    let dev = info.open_device(api).context("couldn't open the keyboard's settings interface (close the AULA app or web tool first)")?;
    drain(&dev);
    write_packet(&dev, &sync_packet())?;
    let _ = read_reply(&dev, CMD_SYNC);
    // Ask in the newer layout; the reply's length says which one the keyboard uses.
    let probe = Light::default_layout(true);
    drain(&dev);
    write_packet(&dev, &probe.get_packet())?;
    let mut reply = read_reply(&dev, CMD_LIGHT)?;
    if reply.is_none() {
        let old = Light::default_layout(false);
        write_packet(&dev, &old.get_packet())?;
        reply = read_reply(&dev, CMD_LIGHT)?;
    }
    let Some(r) = reply else {
        bail!("the keyboard didn't answer the lighting question, so ArkSense left it alone")
    };
    let Some(current) = Light::from_reply(&r) else {
        bail!("the keyboard's lighting reply wasn't in the expected layout, so ArkSense left it alone")
    };
    Ok(Keyboard {
        dev,
        path: info.path().to_string_lossy().into_owned(),
        original: current.clone(),
        current,
        last_write: Some(Instant::now()),
        verified: None,
    })
}

/// Every WIN 60 HE MAX on the cable, and a line for each one that was seen but
/// couldn't be used.
pub fn open_all(api: &hidapi::HidApi) -> (Vec<Box<dyn LightDevice>>, Vec<String>) {
    let mut out: Vec<Box<dyn LightDevice>> = Vec::new();
    let mut problems = Vec::new();
    for info in api.device_list() {
        if info.vendor_id() != VID || !PIDS.contains(&info.product_id()) {
            continue;
        }
        if !USAGE_PAGES.contains(&info.usage_page()) || info.usage() != USAGE {
            continue;
        }
        if !out.is_empty() {
            break; // one keyboard, several matching collections
        }
        match open_one(api, info) {
            Ok(k) => out.push(Box::new(k)),
            Err(e) => problems.push(format!("AULA WIN 60 HE MAX: {e:#}")),
        }
    }
    (out, problems)
}

/// Why no keyboard was used, when an AULA device is plugged in. `None` when
/// nothing from AULA is there, so other people's PCs don't list it.
pub fn missing_reason(api: &hidapi::HidApi, problems: &[String]) -> Option<String> {
    if let Some(p) = problems.first() {
        return Some(p.clone());
    }
    let mut pids: Vec<u16> = api.device_list().filter(|i| i.vendor_id() == VID).map(|i| i.product_id()).collect();
    pids.sort_unstable();
    pids.dedup();
    if pids.is_empty() {
        return None;
    }
    if !pids.iter().any(|p| PIDS.contains(p)) {
        let list: Vec<String> = pids.iter().map(|p| format!("1ca2:{p:04x}")).collect();
        return Some(format!(
            "An AULA device is plugged in ({}), but not the WIN 60 HE MAX (1ca2:1902) this driver knows. Other AULA models aren't written to, because the same maker uses different layouts. Use the cable, not the 2.4 GHz receiver or Bluetooth. If it is on the cable, copy its details from Hardware scan and send them in to ask for support.",
            list.join(", ")
        ));
    }
    Some("Found on USB, but Windows didn't list its settings interface. Unplug the cable, plug it back in and press Rescan.".into())
}

/// The driver's entry points (see drivers/README.md).
pub fn hooks() -> crate::driver::Hooks {
    crate::driver::Hooks { lights: Some(probe), ..Default::default() }
}

fn probe(ctx: &crate::driver::ProbeCtx) -> crate::driver::Probe<Box<dyn LightDevice>> {
    let mut p = crate::driver::Probe::default();
    let Some(api) = ctx.hid else { return p };
    let (found, problems) = open_all(api);
    p.found = found;
    if p.found.is_empty() {
        if let Some(reason) = missing_reason(api, &problems) {
            p.missing.push(crate::Missing { name: "AULA keyboard".into(), kind: DeviceKind::Keyboard, reason });
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_packet_matches_the_configurator() {
        let p = sync_packet();
        assert_eq!(&p[..10], &[0x5c, 6, 1, ((0x35 + 0x5c + 6 + 1 + 0xff) & 0xff) as u8, 1, 2, 3, 4, 0xff, 0xff]);
        assert!(p[10..].iter().all(|&b| b == 0));
    }

    #[test]
    fn light_packet_layout() {
        let mut l = Light::default_layout(true);
        l.colors[0] = Rgb::new(0x11, 0x22, 0x33);
        l.mode = 2;
        l.speed = 3;
        l.brightness = 4;
        l.dynamic_color = Some(0);
        let p = l.set_packet();
        assert_eq!(p[0], 0x5c);
        assert_eq!(p[1], 44);
        assert_eq!(p[2], CMD_LIGHT);
        assert_eq!(p[4], 1); // set
        assert_eq!(&p[5..9], &[0, 0, 0, 0]);
        assert_eq!(&p[9..13], &[0x33, 0x22, 0x11, 0xff]); // B, G, R
        assert_eq!(p[41], 1); // on
        assert_eq!((p[42], p[43], p[44]), (4, 2, 3));
        assert_eq!(p[3], ((0x35u32 + 0x5c + 44 + 24 + p[47] as u32) & 0xff) as u8);
        // Older firmware: one byte shorter.
        let old = Light { dynamic_color: None, ..l };
        assert_eq!(old.set_packet()[1], 43);
    }

    #[test]
    fn reply_round_trip() {
        let mut l = Light::default_layout(true);
        l.colors[3] = Rgb::new(1, 2, 3);
        l.sleep_delay = 9;
        l.super_response = true;
        let back = Light::from_reply(&l.get_packet()).unwrap();
        assert_eq!(back, l);
        let old = Light { dynamic_color: None, ..l.clone() };
        assert_eq!(Light::from_reply(&old.get_packet()).unwrap().dynamic_color, None);
    }

    #[test]
    fn scene_mapping_keeps_the_rest() {
        let mut base = Light::default_layout(true);
        base.sleep_delay = 5;
        base.colors[4] = Rgb::new(9, 9, 9);
        let hw = HwLighting { mode: HwMode::Spectrum, color: Rgb::new(1, 2, 3), rainbow: true, speed: 4, brightness: 0 };
        let l = light_for(&base, &hw);
        assert_eq!((l.mode, l.dynamic_color, l.brightness, l.open), (5, Some(RAINBOW_INDEX), 1, true));
        assert_eq!(l.sleep_delay, 5);
        assert_eq!(l.colors[4], Rgb::new(9, 9, 9));
        let off = light_for(&base, &HwLighting { mode: HwMode::Off, ..hw });
        assert!(!off.open);
        let st = light_for(&base, &HwLighting { mode: HwMode::Static, rainbow: false, ..hw });
        assert_eq!((st.mode, st.static_color, st.colors[0]), (0, 0, Rgb::new(1, 2, 3)));
    }
}
