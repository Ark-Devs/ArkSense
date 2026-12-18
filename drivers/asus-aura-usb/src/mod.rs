//! ASUS Aura USB controller ("AURA LED Controller", USB 0B05:18F3 and friends)
//! as found on ROG Z490 boards like the Maximus XII Extreme.
//!
//! Protocol facts from OpenRGB's AsusAuraUSBController notes
//! (<https://gitlab.com/CalcProgrammer1/OpenRGB>, GPL-2.0). Independent
//! implementation; no OpenRGB code.
//!
//! * 65-byte HID output reports, first byte 0xEC.
//! * `EC 82` -> firmware string at reply[2..18] when reply[1] == 0x02.
//! * `EC B0` -> config table (60 bytes at reply[4..]) when reply[1] == 0x30.
//!   table[0x02] = ARGB headers, table[0x1B] = onboard LEDs,
//!   table[0x1D] = 12 V RGB headers.
//! * `EC 52 53 00 01` once at start (OpenRGB sends it to every board).
//! * Effect select: `EC 35 <effect channel> 00 <shutdown> <mode>`; mode 0xFF is
//!   direct (host-streamed), 4 is the board's own spectrum cycle.
//! * Direct frame: `EC 40 <channel | 0x80 on last packet> <offset> <count> RGB...`,
//!   20 LEDs per packet. Onboard LEDs are direct channel 4; ARGB header n is
//!   direct channel n.
//! * Effect channels: the onboard group is channel 0 and ARGB header n is n+1,
//!   except on "AULA3-AR32" firmware where ARGB header n is n and the onboard
//!   group comes after them.
//! * `EC 3F 55` saves to the board's flash. We never send it, so nothing we do
//!   survives a power cycle: a reboot always brings back the BIOS lighting.

use crate::{Control, DeviceKind, LightDevice, ZoneInfo};
use anyhow::{bail, Result};
use arklight_core::config::ExitBehavior;
use arklight_core::Rgb;

pub const VID: u16 = 0x0B05;
pub const MAINBOARD_PIDS: &[u16] = &[0x18F3, 0x1939, 0x19AF, 0x1AA6, 0x1BED];
pub const LEN: usize = 65;
pub const LEDS_PER_PACKET: usize = 20;
pub const MODE_DIRECT: u8 = 0xFF;
pub const MODE_STATIC: u8 = 1;
pub const MODE_SPECTRUM: u8 = 4;
pub const MODE_OFF: u8 = 0;
pub const DIRECT_APPLY: u8 = 0x80;
pub const MAX_ARGB_LEDS: usize = 500;
pub const DEFAULT_ARGB_LEDS: usize = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub onboard_leds: usize,
    pub argb_headers: usize,
    /// Effect channel of the onboard group.
    pub onboard_effect: u8,
    /// Effect channel per ARGB header.
    pub argb_effect: Vec<u8>,
}

pub fn parse_layout(table: &[u8; 60], firmware: &str) -> Layout {
    let onboard = table[0x1B] as usize;
    let argb = table[0x02] as usize;
    let from_zero = firmware.starts_with("AULA3-AR32");
    let (onboard_effect, argb_effect) = if from_zero {
        (argb as u8, (0..argb as u8).collect())
    } else if onboard > 0 {
        (0, (1..=argb as u8).collect())
    } else {
        (0, (0..argb as u8).collect())
    };
    Layout { onboard_leds: onboard, argb_headers: argb, onboard_effect, argb_effect }
}

pub fn cmd(bytes: &[u8]) -> [u8; LEN] {
    let mut b = [0u8; LEN];
    b[0] = 0xEC;
    b[1..1 + bytes.len()].copy_from_slice(bytes);
    b
}

pub fn effect_packet(effect_channel: u8, mode: u8) -> [u8; LEN] {
    cmd(&[0x35, effect_channel, 0x00, 0x00, mode])
}

/// Mask-addressed colour for the onboard group (used for exit colours).
pub fn effect_color_packet(start: usize, colors: &[Rgb]) -> [u8; LEN] {
    let n = colors.len().min(16);
    let mask: u16 = (((1u32 << n) - 1) << start) as u16;
    let mut b = cmd(&[0x36, (mask >> 8) as u8, (mask & 0xFF) as u8, 0x00]);
    for (i, c) in colors.iter().take(n).enumerate() {
        let o = 5 + 3 * (start + i);
        if o + 2 < LEN {
            b[o] = c.r;
            b[o + 1] = c.g;
            b[o + 2] = c.b;
        }
    }
    b
}

/// Split a frame for one direct channel into packets.
pub fn direct_packets(channel: u8, colors: &[Rgb]) -> Vec<[u8; LEN]> {
    let mut out = Vec::new();
    let total = colors.len();
    let mut done = 0usize;
    while done < total {
        let n = (total - done).min(LEDS_PER_PACKET);
        let last = done + n >= total;
        let mut c = channel;
        if last {
            c |= DIRECT_APPLY;
        }
        // Offsets past 255 set a high-bit flag, as the vendor does.
        let mut offset = done;
        if offset > 255 {
            c |= 0x10;
            offset -= 256;
        }
        let mut b = cmd(&[0x40, c, offset as u8, n as u8]);
        for (i, px) in colors[done..done + n].iter().enumerate() {
            b[5 + i * 3] = px.r;
            b[6 + i * 3] = px.g;
            b[7 + i * 3] = px.b;
        }
        out.push(b);
        done += n;
    }
    out
}

pub struct AuraBoard {
    dev: hidapi::HidDevice,
    pid: u16,
    firmware: String,
    layout: Layout,
    argb_leds: Vec<usize>,
    in_direct: bool,
}

impl AuraBoard {
    fn write(&self, b: &[u8; LEN]) -> Result<()> {
        self.dev.write(b)?;
        Ok(())
    }

    fn query(dev: &hidapi::HidDevice, b: &[u8; LEN]) -> Result<[u8; LEN]> {
        dev.write(b)?;
        let mut r = [0u8; LEN];
        let n = dev.read_timeout(&mut r, 500)?;
        if n == 0 {
            bail!("no reply from the Aura controller");
        }
        Ok(r)
    }

    fn enter_direct(&mut self) -> Result<()> {
        if self.in_direct {
            return Ok(());
        }
        if self.layout.onboard_leds > 0 {
            self.write(&effect_packet(self.layout.onboard_effect, MODE_DIRECT))?;
        }
        for &ch in &self.layout.argb_effect {
            self.write(&effect_packet(ch, MODE_DIRECT))?;
        }
        self.in_direct = true;
        Ok(())
    }

    fn set_all_effect(&mut self, mode: u8) -> Result<()> {
        if self.layout.onboard_leds > 0 {
            self.write(&effect_packet(self.layout.onboard_effect, mode))?;
        }
        for &ch in &self.layout.argb_effect {
            self.write(&effect_packet(ch, mode))?;
        }
        self.in_direct = false;
        Ok(())
    }
}

impl LightDevice for AuraBoard {
    fn key(&self) -> String {
        format!("aura:{:04x}:{:04x}", VID, self.pid)
    }
    fn name(&self) -> String {
        "ASUS Aura (motherboard)".into()
    }
    fn kind(&self) -> DeviceKind {
        DeviceKind::Motherboard
    }
    fn control(&self) -> Control {
        Control::Stream
    }
    fn detail(&self) -> String {
        format!(
            "Firmware {}, {} onboard LEDs, {} ARGB headers",
            if self.firmware.is_empty() { "?" } else { &self.firmware },
            self.layout.onboard_leds,
            self.layout.argb_headers
        )
    }
    fn zones(&self) -> Vec<ZoneInfo> {
        let mut z = Vec::new();
        if self.layout.onboard_leds > 0 {
            z.push(ZoneInfo {
                key: format!("{}:onboard", self.key()),
                name: "Onboard LEDs".into(),
                leds: self.layout.onboard_leds,
                resizable: false,
            });
        }
        for (i, &n) in self.argb_leds.iter().enumerate() {
            z.push(ZoneInfo {
                key: format!("{}:argb{}", self.key(), i + 1),
                name: format!("ARGB header {}", i + 1),
                leds: n,
                resizable: true,
            });
        }
        z
    }
    fn set_zone_leds(&mut self, zone: usize, leds: usize) {
        let i = if self.layout.onboard_leds > 0 { zone.wrapping_sub(1) } else { zone };
        if let Some(n) = self.argb_leds.get_mut(i) {
            *n = leds.min(MAX_ARGB_LEDS);
        }
    }
    fn push_frame(&mut self, zones: &[Vec<Rgb>]) -> Result<()> {
        self.enter_direct()?;
        let mut zi = 0;
        if self.layout.onboard_leds > 0 {
            if let Some(c) = zones.get(zi) {
                for p in direct_packets(0x04, c) {
                    self.write(&p)?;
                }
            }
            zi += 1;
        }
        for h in 0..self.layout.argb_headers {
            if let Some(c) = zones.get(zi + h) {
                if !c.is_empty() {
                    for p in direct_packets(h as u8, c) {
                        self.write(&p)?;
                    }
                }
            }
        }
        Ok(())
    }
    fn release(&mut self, how: ExitBehavior, color: Rgb) -> Result<()> {
        match how {
            ExitBehavior::HardwareRainbow => self.set_all_effect(MODE_SPECTRUM),
            ExitBehavior::Off => self.set_all_effect(MODE_OFF),
            ExitBehavior::KeepColor => {
                // Direct mode keeps the last frame shown until something else
                // takes over, so paint the colour once and leave it.
                let zones: Vec<Vec<Rgb>> = self.zones().iter().map(|z| vec![color; z.leds]).collect();
                self.push_frame(&zones)
            }
        }
    }
}

pub fn open_all(api: &hidapi::HidApi) -> Result<Vec<Box<dyn LightDevice>>> {
    let mut out: Vec<Box<dyn LightDevice>> = Vec::new();
    for info in api.device_list() {
        if info.vendor_id() != VID || !MAINBOARD_PIDS.contains(&info.product_id()) {
            continue;
        }
        // One board can list several collections; the 0xFF72 one is the
        // lighting interface where a usage page is reported.
        if info.usage_page() != 0 && info.usage_page() != 0xFF72 && info.usage_page() < 0xFF00 {
            continue;
        }
        let dev = match info.open_device(api) {
            Ok(d) => d,
            Err(e) => {
                log::warn!("Aura {:04x}: {e}", info.product_id());
                continue;
            }
        };
        let fw = AuraBoard::query(&dev, &cmd(&[0x82]))?;
        let firmware = if fw[1] == 0x02 {
            String::from_utf8_lossy(&fw[2..18]).trim_end_matches('\0').trim().to_string()
        } else {
            String::new()
        };
        let cfg = AuraBoard::query(&dev, &cmd(&[0xB0]))?;
        if cfg[1] != 0x30 {
            log::warn!("Aura {:04x}: config table not readable", info.product_id());
            continue;
        }
        let mut table = [0u8; 60];
        table.copy_from_slice(&cfg[4..64]);
        let layout = parse_layout(&table, &firmware);
        dev.write(&cmd(&[0x52, 0x53, 0x00, 0x01]))?;
        log::info!("Aura {:04x} fw {firmware}: {layout:?}", info.product_id());
        out.push(Box::new(AuraBoard {
            dev,
            pid: info.product_id(),
            firmware,
            argb_leds: vec![DEFAULT_ARGB_LEDS; layout.argb_headers],
            layout,
            in_direct: false,
        }));
        break; // one controller per board
    }
    Ok(out)
}

/// The driver's entry points (see drivers/README.md).
pub fn hooks() -> crate::driver::Hooks {
    crate::driver::Hooks { lights: Some(probe), ..Default::default() }
}

fn probe(ctx: &crate::driver::ProbeCtx) -> crate::driver::Probe<Box<dyn LightDevice>> {
    let mut p = crate::driver::Probe::default();
    let Some(api) = ctx.hid else { return p };
    match open_all(api) {
        Ok(v) => p.found = v,
        Err(e) => p.notes.push(format!("ASUS Aura: {e:#}")),
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets_split_at_20() {
        let colors = vec![Rgb::new(1, 2, 3); 45];
        let p = direct_packets(2, &colors);
        assert_eq!(p.len(), 3);
        assert_eq!(&p[0][..5], &[0xEC, 0x40, 2, 0, 20]);
        assert_eq!(&p[1][..5], &[0xEC, 0x40, 2, 20, 20]);
        assert_eq!(&p[2][..5], &[0xEC, 0x40, 2 | 0x80, 40, 5]);
        assert_eq!(&p[0][5..8], &[1, 2, 3]);
    }

    #[test]
    fn layout_channels() {
        let mut t = [0u8; 60];
        t[0x02] = 3;
        t[0x1B] = 6;
        let a = parse_layout(&t, "AULA3-AR32-0207");
        assert_eq!(a.onboard_effect, 3);
        assert_eq!(a.argb_effect, vec![0, 1, 2]);
        let b = parse_layout(&t, "AULA3-6K75-0207");
        assert_eq!(b.onboard_effect, 0);
        assert_eq!(b.argb_effect, vec![1, 2, 3]);
    }

    #[test]
    fn effect_packet_layout() {
        assert_eq!(&effect_packet(1, MODE_DIRECT)[..6], &[0xEC, 0x35, 1, 0, 0, 0xFF]);
    }
}
