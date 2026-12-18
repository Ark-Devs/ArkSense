//! OpenRGB, as a client of its SDK server (Network tab: "SDK Server", TCP 6742).
//!
//! OpenRGB already knows hundreds of RGB devices: RAM, GPUs, coolers, mice, headsets,
//! other boards. When it runs with its SDK server on, ArkSense lists every device it
//! found and streams the scene to them like any other zone. ArkSense only speaks the
//! documented network protocol; no OpenRGB code is included (OpenRGB is GPL-2.0).
//!
//! We speak protocol version 0 (we never send a version request), which every
//! server version accepts and which keeps the device description small:
//! no vendor string, no brightness fields, no zone segments.

use crate::{Control, DeviceKind, LightDevice, ZoneInfo};
use anyhow::{anyhow, bail, Context, Result};
use arklight_core::config::ExitBehavior;
use arklight_core::Rgb;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 6742;

const REQUEST_CONTROLLER_COUNT: u32 = 0;
const REQUEST_CONTROLLER_DATA: u32 = 1;
const SET_CLIENT_NAME: u32 = 50;
const UPDATE_LEDS: u32 = 1050;
const SET_CUSTOM_MODE: u32 = 1100;
const UPDATE_MODE: u32 = 1101;

/// OpenRGB's device types, as the server numbers them.
pub fn type_label(t: i32) -> &'static str {
    match t {
        0 => "Motherboard",
        1 => "RAM",
        2 => "Graphics card",
        3 => "Cooler",
        4 => "LED strip",
        5 => "Keyboard",
        6 => "Mouse",
        7 => "Mouse mat",
        8 => "Headset",
        9 => "Headset stand",
        10 => "Gamepad",
        11 => "Light",
        12 => "Speaker",
        13 => "Virtual",
        14 => "Storage",
        15 => "Case",
        16 => "Microphone",
        _ => "Accessory",
    }
}

pub fn header(device: u32, packet: u32, len: u32) -> [u8; 16] {
    let mut h = [0u8; 16];
    h[0..4].copy_from_slice(b"ORGB");
    h[4..8].copy_from_slice(&device.to_le_bytes());
    h[8..12].copy_from_slice(&packet.to_le_bytes());
    h[12..16].copy_from_slice(&len.to_le_bytes());
    h
}

/// The body of an "update LEDs" packet: total size, count, then R G B 0 per LED.
pub fn update_leds_body(colors: &[Rgb]) -> Vec<u8> {
    let n = colors.len().min(u16::MAX as usize);
    let size = 4 + 2 + 4 * n;
    let mut b = Vec::with_capacity(size);
    b.extend_from_slice(&(size as u32).to_le_bytes());
    b.extend_from_slice(&(n as u16).to_le_bytes());
    for c in &colors[..n] {
        b.extend_from_slice(&[c.r, c.g, c.b, 0]);
    }
    b
}

struct Cur<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Cur<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.i + n > self.b.len() {
            bail!("controller description ended early");
        }
        let s = &self.b[self.i..self.i + n];
        self.i += n;
        Ok(s)
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32> {
        Ok(self.u32()? as i32)
    }
    fn string(&mut self) -> Result<String> {
        let n = self.u16()? as usize;
        let raw = self.take(n)?;
        let raw = raw.strip_suffix(&[0]).unwrap_or(raw);
        Ok(String::from_utf8_lossy(raw).into_owned())
    }
}

#[derive(Debug, Clone)]
pub struct ZoneDesc {
    pub name: String,
    pub leds: usize,
}

/// What we keep from a protocol-0 controller description.
#[derive(Debug, Clone)]
pub struct ControllerDesc {
    pub kind: i32,
    pub name: String,
    pub description: String,
    pub location: String,
    pub serial: String,
    pub zones: Vec<ZoneDesc>,
    pub leds: usize,
    pub active_mode: i32,
    /// The active mode exactly as the server sent it, to put back on exit.
    pub active_mode_raw: Vec<u8>,
    /// Whether the device has a "Direct" or "Custom" mode we can stream to.
    pub can_stream: bool,
}

pub fn parse_controller(data: &[u8]) -> Result<ControllerDesc> {
    let mut c = Cur { b: data, i: 0 };
    let _size = c.u32()?;
    let kind = c.i32()?;
    let name = c.string()?;
    let description = c.string()?;
    let _version = c.string()?;
    let serial = c.string()?;
    let location = c.string()?;
    let num_modes = c.u16()?;
    let active_mode = c.i32()?;
    let mut active_mode_raw = Vec::new();
    let mut can_stream = false;
    for m in 0..num_modes as i32 {
        let start = c.i;
        let mname = c.string()?;
        let _value = c.i32()?;
        let _flags = c.u32()?;
        for _ in 0..7 {
            // speed min/max, colours min/max, speed, direction, colour mode
            c.u32()?;
        }
        let ncol = c.u16()? as usize;
        c.take(4 * ncol)?;
        let lower = mname.to_ascii_lowercase();
        if lower == "direct" || lower == "custom" {
            can_stream = true;
        }
        if m == active_mode {
            active_mode_raw = data[start..c.i].to_vec();
        }
    }
    let num_zones = c.u16()?;
    let mut zones = Vec::new();
    for _ in 0..num_zones {
        let zname = c.string()?;
        let _ztype = c.i32()?;
        let _min = c.u32()?;
        let _max = c.u32()?;
        let count = c.u32()? as usize;
        let matrix_len = c.u16()? as usize;
        c.take(matrix_len)?;
        zones.push(ZoneDesc { name: zname, leds: count });
    }
    let num_leds = c.u16()? as usize;
    Ok(ControllerDesc { kind, name, description, location, serial, zones, leds: num_leds, active_mode, active_mode_raw, can_stream })
}

/// One connection, shared by every device it found.
pub struct Conn {
    s: TcpStream,
}

impl Conn {
    pub fn connect(host: &str, port: u16) -> Result<Conn> {
        let addr = (host, port)
            .to_socket_addrs()
            .context("OpenRGB address")?
            .next()
            .ok_or_else(|| anyhow!("OpenRGB address"))?;
        let s = TcpStream::connect_timeout(&addr, Duration::from_millis(400))
            .map_err(|_| anyhow!("OpenRGB isn't answering on {host}:{port}"))?;
        s.set_read_timeout(Some(Duration::from_secs(3)))?;
        s.set_write_timeout(Some(Duration::from_secs(2)))?;
        s.set_nodelay(true)?;
        let mut c = Conn { s };
        c.send(0, SET_CLIENT_NAME, b"ArkSense\0")?;
        Ok(c)
    }

    fn send(&mut self, dev: u32, packet: u32, body: &[u8]) -> Result<()> {
        let mut out = header(dev, packet, body.len() as u32).to_vec();
        out.extend_from_slice(body);
        self.s.write_all(&out)?;
        Ok(())
    }

    /// Read until a reply with this packet id comes; skip anything else
    /// (the server also sends "device list changed" notices).
    fn reply(&mut self, packet: u32) -> Result<Vec<u8>> {
        for _ in 0..16 {
            let mut h = [0u8; 16];
            self.s.read_exact(&mut h)?;
            if &h[0..4] != b"ORGB" {
                bail!("OpenRGB sent something unexpected");
            }
            let id = u32::from_le_bytes(h[8..12].try_into().unwrap());
            let len = u32::from_le_bytes(h[12..16].try_into().unwrap()) as usize;
            if len > 8 << 20 {
                bail!("OpenRGB reply too large");
            }
            let mut body = vec![0u8; len];
            self.s.read_exact(&mut body)?;
            if id == packet {
                return Ok(body);
            }
        }
        bail!("no reply from OpenRGB")
    }

    /// Throw away notices the server pushed while we were streaming.
    fn drain(&mut self) {
        let _ = self.s.set_nonblocking(true);
        let mut buf = [0u8; 4096];
        while let Ok(n) = self.s.read(&mut buf) {
            if n == 0 {
                break;
            }
        }
        let _ = self.s.set_nonblocking(false);
    }

    /// How many devices the server has now. Cheap: used to notice when
    /// OpenRGB finishes a slow scan (RAM over SMBus can take a minute).
    pub fn count(&mut self) -> Result<u32> {
        self.send(0, REQUEST_CONTROLLER_COUNT, &[])?;
        let r = self.reply(REQUEST_CONTROLLER_COUNT)?;
        Ok(u32::from_le_bytes(r.get(0..4).ok_or_else(|| anyhow!("bad count"))?.try_into().unwrap()))
    }

    pub fn controllers(&mut self) -> Result<Vec<ControllerDesc>> {
        self.send(0, REQUEST_CONTROLLER_COUNT, &[])?;
        let r = self.reply(REQUEST_CONTROLLER_COUNT)?;
        let n = u32::from_le_bytes(r.get(0..4).ok_or_else(|| anyhow!("bad count"))?.try_into().unwrap());
        let mut out = Vec::new();
        for i in 0..n.min(256) {
            self.send(i, REQUEST_CONTROLLER_DATA, &[])?;
            let data = self.reply(REQUEST_CONTROLLER_DATA)?;
            out.push(parse_controller(&data).with_context(|| format!("OpenRGB device {i}"))?);
        }
        Ok(out)
    }
}

pub type SharedConn = Arc<Mutex<Conn>>;

pub struct OpenRgbDevice {
    conn: SharedConn,
    index: u32,
    desc: ControllerDesc,
    custom_set: bool,
    /// A short, numbered name when several identical devices are found, such
    /// as "RAM 1" to "RAM 4" for four sticks that all call themselves "ENE DRAM".
    label: Option<String>,
}

/// Zone names OpenRGB uses when it doesn't know what a channel is for.
fn generic_zone_name(n: &str) -> bool {
    let n = n.trim();
    n.is_empty() || n.eq_ignore_ascii_case("unknown")
}

/// Numbered labels for devices of a type that come more than once.
fn labels(descs: &[ControllerDesc]) -> Vec<Option<String>> {
    let mut seen = std::collections::HashMap::<i32, usize>::new();
    descs
        .iter()
        .map(|d| {
            let total = descs.iter().filter(|o| o.kind == d.kind && o.name == d.name).count();
            if d.kind != 1 && total < 2 {
                return None;
            }
            let n = seen.entry(d.kind).or_insert(0);
            *n += 1;
            Some(format!("{} {n}", type_label(d.kind)))
        })
        .collect()
}

/// Connect and list every device OpenRGB found. `skip` decides which to leave to
/// ArkSense's own drivers (so two programs don't drive the same board).
pub fn open_all(host: &str, port: u16, skip: impl Fn(&ControllerDesc) -> bool) -> Result<Vec<Box<dyn LightDevice>>> {
    let mut conn = Conn::connect(host, port)?;
    let list = conn.controllers()?;
    let conn = Arc::new(Mutex::new(conn));
    let kept: Vec<(usize, ControllerDesc)> = list.into_iter().enumerate().filter(|(_, d)| d.leds > 0 && !skip(d)).collect();
    let names = labels(&kept.iter().map(|(_, d)| d.clone()).collect::<Vec<_>>());
    Ok(kept
        .into_iter()
        .zip(names)
        .map(|((i, desc), label)| {
            Box::new(OpenRgbDevice { conn: conn.clone(), index: i as u32, desc, custom_set: false, label }) as Box<dyn LightDevice>
        })
        .collect())
}

impl OpenRgbDevice {
    fn with<T>(&self, f: impl FnOnce(&mut Conn) -> Result<T>) -> Result<T> {
        let mut c = self.conn.lock().map_err(|_| anyhow!("OpenRGB connection"))?;
        f(&mut c)
    }

    fn send_colors(&mut self, colors: &[Rgb]) -> Result<()> {
        if !self.custom_set {
            let i = self.index;
            self.with(|c| c.send(i, SET_CUSTOM_MODE, &[]))?;
            self.custom_set = true;
        }
        let body = update_leds_body(colors);
        let i = self.index;
        self.with(|c| {
            c.drain();
            c.send(i, UPDATE_LEDS, &body)
        })
    }
}

impl LightDevice for OpenRgbDevice {
    fn key(&self) -> String {
        let id = if self.desc.serial.trim().is_empty() { &self.desc.location } else { &self.desc.serial };
        format!("openrgb:{}:{}", self.desc.name, id)
    }
    fn name(&self) -> String {
        match &self.label {
            Some(l) => format!("{l} ({})", self.desc.name),
            None => self.desc.name.clone(),
        }
    }
    fn location(&self) -> Option<String> {
        Some(self.desc.location.clone())
    }
    fn kind(&self) -> DeviceKind {
        DeviceKind::OpenRgb
    }
    fn control(&self) -> Control {
        Control::Stream
    }
    fn detail(&self) -> String {
        format!(
            "{} through OpenRGB, {} LEDs{}",
            type_label(self.desc.kind),
            self.desc.leds,
            if self.desc.can_stream { "" } else { ". This device has no direct mode, so updates may be slow" }
        )
    }
    fn zones(&self) -> Vec<ZoneInfo> {
        self.desc
            .zones
            .iter()
            .enumerate()
            .filter(|(_, z)| z.leds > 0)
            .map(|(i, z)| {
                let short = self.label.clone().unwrap_or_else(|| self.desc.name.clone());
                let name = if generic_zone_name(&z.name) {
                    if self.desc.zones.len() > 1 { format!("{short} part {}", i + 1) } else { short }
                } else if self.label.is_some() {
                    format!("{short} {}", z.name.trim())
                } else {
                    z.name.clone()
                };
                ZoneInfo { key: format!("{}:{i}", self.key()), name, leds: z.leds, resizable: false }
            })
            .collect()
    }
    fn push_frame(&mut self, zones: &[Vec<Rgb>]) -> Result<()> {
        // OpenRGB numbers LEDs zone by zone, so the zones laid end to end are the device.
        let mut all: Vec<Rgb> = Vec::with_capacity(self.desc.leds);
        let mut zi = 0;
        for z in &self.desc.zones {
            if z.leds == 0 {
                continue;
            }
            let src = zones.get(zi);
            for k in 0..z.leds {
                all.push(src.and_then(|v| v.get(k)).copied().unwrap_or(Rgb::BLACK));
            }
            zi += 1;
        }
        all.resize(self.desc.leds, Rgb::BLACK);
        self.send_colors(&all)
    }
    fn release(&mut self, how: ExitBehavior, color: Rgb) -> Result<()> {
        match how {
            ExitBehavior::KeepColor => self.send_colors(&vec![color; self.desc.leds]),
            ExitBehavior::Off => self.send_colors(&vec![Rgb::BLACK; self.desc.leds]),
            ExitBehavior::HardwareRainbow => {
                // Put back the mode the device was in before ArkSense started.
                if self.desc.active_mode_raw.is_empty() {
                    return Ok(());
                }
                let mut body = Vec::new();
                let size = 4 + 4 + self.desc.active_mode_raw.len();
                body.extend_from_slice(&(size as u32).to_le_bytes());
                body.extend_from_slice(&self.desc.active_mode.to_le_bytes());
                body.extend_from_slice(&self.desc.active_mode_raw);
                let i = self.index;
                self.with(|c| c.send(i, UPDATE_MODE, &body))
            }
        }
    }
}

/// The driver's entry points (see drivers/README.md). Opened by the engine when OpenRGB is turned on, not by scanning USB.
pub fn hooks() -> crate::driver::Hooks {
    crate::driver::Hooks::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &mut Vec<u8>, t: &str) {
        v.extend_from_slice(&((t.len() + 1) as u16).to_le_bytes());
        v.extend_from_slice(t.as_bytes());
        v.push(0);
    }

    /// A protocol-0 description of a two-zone RAM stick with Direct and Rainbow modes.
    fn sample() -> Vec<u8> {
        let mut v = vec![0, 0, 0, 0];
        v.extend_from_slice(&1i32.to_le_bytes());
        s(&mut v, "Test RAM");
        s(&mut v, "desc");
        s(&mut v, "1.0");
        s(&mut v, "SN1");
        s(&mut v, "I2C: 0x58");
        v.extend_from_slice(&2u16.to_le_bytes());
        v.extend_from_slice(&1i32.to_le_bytes()); // active mode = Rainbow
        for (name, ncol) in [("Direct", 0u16), ("Rainbow", 1)] {
            s(&mut v, name);
            v.extend_from_slice(&0i32.to_le_bytes());
            v.extend_from_slice(&0u32.to_le_bytes());
            for _ in 0..7 {
                v.extend_from_slice(&0u32.to_le_bytes());
            }
            v.extend_from_slice(&ncol.to_le_bytes());
            for _ in 0..ncol {
                v.extend_from_slice(&[255, 0, 0, 0]);
            }
        }
        v.extend_from_slice(&2u16.to_le_bytes());
        for (name, n, matrix) in [("Top", 4u32, 0u16), ("Bottom", 6, 12)] {
            s(&mut v, name);
            v.extend_from_slice(&0i32.to_le_bytes());
            v.extend_from_slice(&n.to_le_bytes());
            v.extend_from_slice(&n.to_le_bytes());
            v.extend_from_slice(&n.to_le_bytes());
            v.extend_from_slice(&matrix.to_le_bytes());
            v.extend(std::iter::repeat(7u8).take(matrix as usize));
        }
        v.extend_from_slice(&10u16.to_le_bytes());
        v
    }

    #[test]
    fn parses_protocol_zero_description() {
        let d = parse_controller(&sample()).unwrap();
        assert_eq!(d.name, "Test RAM");
        assert_eq!(type_label(d.kind), "RAM");
        assert_eq!(d.zones.len(), 2);
        assert_eq!(d.zones[1].leds, 6);
        assert_eq!(d.leds, 10);
        assert!(d.can_stream);
        assert_eq!(d.active_mode, 1);
        assert!(d.active_mode_raw.starts_with(&[8, 0, b'R']));
    }

    #[test]
    fn truncated_description_is_an_error() {
        let b = sample();
        assert!(parse_controller(&b[..b.len() - 5]).is_err());
    }

    #[test]
    fn packet_layouts() {
        let h = header(3, UPDATE_LEDS, 14);
        assert_eq!(&h[0..4], b"ORGB");
        assert_eq!(u32::from_le_bytes(h[4..8].try_into().unwrap()), 3);
        assert_eq!(u32::from_le_bytes(h[8..12].try_into().unwrap()), 1050);
        let b = update_leds_body(&[Rgb { r: 1, g: 2, b: 3 }, Rgb { r: 4, g: 5, b: 6 }]);
        assert_eq!(b, vec![14, 0, 0, 0, 2, 0, 1, 2, 3, 0, 4, 5, 6, 0]);
    }

    #[test]
    fn identical_ram_sticks_get_numbers() {
        let d = |kind: i32, name: &str| ControllerDesc {
            kind,
            name: name.into(),
            description: String::new(),
            location: String::new(),
            serial: String::new(),
            zones: vec![ZoneDesc { name: "Unknown".into(), leds: 8 }],
            leds: 8,
            active_mode: 0,
            active_mode_raw: Vec::new(),
            can_stream: true,
        };
        let v = vec![d(1, "ENE DRAM"), d(0, "Board"), d(1, "ENE DRAM"), d(1, "ENE DRAM"), d(1, "ENE DRAM")];
        let l = labels(&v);
        assert_eq!(l, vec![Some("RAM 1".into()), None, Some("RAM 2".into()), Some("RAM 3".into()), Some("RAM 4".into())]);
        assert!(generic_zone_name(" Unknown "));
        assert!(!generic_zone_name("DRAM"));
    }
}
