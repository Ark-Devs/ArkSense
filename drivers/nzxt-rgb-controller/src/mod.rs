//! NZXT RGB controllers on USB (vendor 0x1E71): the RGB & Fan Controller built
//! into the H9 Elite and H9 Flow cases, the stand-alone RGB Controller, Smart
//! Device V2 and HUE 2. Fans like the F120 RGB Duo plug into these, and the
//! controller reports what is on each channel, so the LED counts are read from
//! the hardware.
//!
//! Ported from nzxtcli 0.1.1 by its authors (MIT licence,
//! https://docs.rs/crate/nzxtcli/0.1.1): the product-id table, the accessory
//! table, the channel query (`20 03` → `21 03`), the direct colour packets
//! (`22 1g`, 20 LEDs each, green-red-blue order) and the apply packet
//! (`22 a0`). Everything around those is ArkSense's own. See CREDITS.md.
//!
//! Lighting only. The fan speed side of the RGB & Fan Controller is not driven.
//! NZXT CAM and SignalRGB write to the same controller; run only one of them.

use anyhow::{bail, Context, Result};
use arklight_core::config::ExitBehavior;
use arklight_core::Rgb;

use crate::{Control, DeviceKind, LightDevice, ZoneInfo};

pub const VID: u16 = 0x1E71;

/// Product id → (name, RGB channels). From nzxtcli's table; coolers left out.
pub const KNOWN: &[(u16, &str, usize)] = &[
    (0x2009, "NZXT RGB & Fan Controller", 2),
    (0x2010, "NZXT RGB & Fan Controller", 2),
    (0x200E, "NZXT RGB & Fan Controller", 2),
    (0x2011, "NZXT RGB & Fan Controller", 6),
    (0x2019, "NZXT RGB & Fan Controller", 6),
    (0x2020, "NZXT RGB & Fan Controller", 6),
    (0x201F, "NZXT RGB & Fan Controller", 6),
    (0x2022, "NZXT RGB & Fan Controller", 6),
    (0x2001, "NZXT HUE 2", 4),
    (0x2002, "NZXT HUE 2 Ambient", 2),
    (0x2012, "NZXT RGB Controller", 3),
    (0x2021, "NZXT RGB Controller", 3),
    (0x2006, "NZXT Smart Device V2", 2),
    (0x200D, "NZXT Smart Device V2", 2),
    (0x200F, "NZXT Smart Device V2", 2),
];

/// Each channel reports up to six accessories.
const SLOTS: usize = 6;
const LEDS_PER_PACKET: usize = 20;

/// Accessory id → (LEDs, name).
pub fn accessory(id: u8) -> Option<(usize, &'static str)> {
    Some(match id {
        0x01 => (10, "HUE+ strip"),
        0x02 => (8, "Aer RGB fan"),
        0x04 => (10, "HUE 2 strip"),
        0x05 => (8, "HUE 2 strip"),
        0x06 => (6, "HUE 2 strip"),
        0x08 => (14, "HUE 2 cable comb"),
        0x09 => (15, "HUE 2 underglow 300 mm"),
        0x0a => (10, "HUE 2 underglow 200 mm"),
        0x0b => (8, "Aer RGB 2 120 mm"),
        0x0c => (8, "Aer RGB 2 140 mm"),
        0x10 => (8, "Kraken X3 ring"),
        0x11 => (1, "Kraken X3 logo"),
        0x13 => (18, "F120 RGB"),
        0x14 => (18, "F140 RGB"),
        0x15 => (20, "F120 RGB Duo"),
        0x16 => (20, "F140 RGB Duo"),
        0x17 => (8, "F120 RGB Core"),
        0x18 => (8, "F140 RGB Core"),
        0x19 => (8, "F120 RGB Core (case)"),
        0x1d => (24, "F360 RGB Core (case)"),
        0x1e => (24, "Kraken Elite ring"),
        _ => return None,
    })
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Channel {
    /// Channel number on the controller, from 0.
    pub index: usize,
    pub leds: usize,
    /// Accessory names in chain order.
    pub parts: Vec<&'static str>,
}

impl Channel {
    /// "3× F120 RGB Duo", or "F120 RGB Duo + HUE 2 strip".
    pub fn summary(&self) -> String {
        let mut out: Vec<String> = Vec::new();
        let mut i = 0;
        while i < self.parts.len() {
            let n = self.parts[i..].iter().take_while(|p| **p == self.parts[i]).count();
            out.push(if n > 1 { format!("{n}× {}", self.parts[i]) } else { self.parts[i].to_string() });
            i += n;
        }
        out.join(" + ")
    }
}

/// Reads the reply to `20 03`. The accessory ids for channel c start at byte
/// 0x0f + 6·c. Channels with nothing recognised plugged in are left out.
pub fn parse_channels(reply: &[u8], channels: usize) -> Vec<Channel> {
    let mut out = Vec::new();
    for c in 0..channels {
        let start = 0x0f + SLOTS * c;
        let mut ch = Channel { index: c, ..Default::default() };
        for s in 0..SLOTS {
            let Some(&id) = reply.get(start + s) else { break };
            if let Some((leds, name)) = accessory(id) {
                ch.leds += leds;
                ch.parts.push(name);
            }
        }
        if ch.leds > 0 {
            out.push(ch);
        }
    }
    out
}

/// Finds a `21 03` reply at the start of a report, or one byte in when a
/// report id was left on the front.
pub fn find_channel_reply(r: &[u8], count: usize) -> Option<Vec<Channel>> {
    for off in 0..=1 {
        let r = r.get(off..)?;
        if r.len() >= 0x0f + SLOTS && r[0] == 0x21 && r[1] == 0x03 {
            return Some(parse_channels(r, count));
        }
    }
    None
}

/// The colour packets for one channel: groups of 20 LEDs, then apply.
pub fn frame_packets(channel: usize, colors: &[Rgb]) -> Vec<[u8; 64]> {
    let mut out = Vec::new();
    for (group, chunk) in colors.chunks(LEDS_PER_PACKET).enumerate() {
        let mut p = [0u8; 64];
        p[0] = 0x22;
        p[1] = 0x10 | (group as u8 & 0x0f);
        p[2] = 1u8 << channel;
        for (i, c) in chunk.iter().enumerate() {
            p[4 + i * 3] = c.g;
            p[5 + i * 3] = c.r;
            p[6 + i * 3] = c.b;
        }
        out.push(p);
    }
    let mut apply = [0u8; 64];
    apply[0] = 0x22;
    apply[1] = 0xa0;
    apply[2] = 1u8 << channel;
    apply[4] = 0x01;
    apply[7] = 0x28;
    apply[0x0a] = 0x80;
    apply[0x0c] = 0x32;
    apply[0x0f] = 0x01;
    out.push(apply);
    out
}

pub struct Nzxt {
    dev: hidapi::HidDevice,
    pid: u16,
    name: &'static str,
    channels: Vec<Channel>,
    /// Windows' HID layer wants a leading 0 for devices without numbered
    /// reports. Which one this controller needs is found on the first write.
    pad: bool,
    serial: String,
    /// The controller never listed what's plugged in, so the channels are a
    /// guess the user can correct.
    guessed: bool,
}

impl Nzxt {
    fn write(&mut self, p: &[u8; 64]) -> Result<()> {
        if !self.pad {
            if self.dev.write(p).is_ok() {
                return Ok(());
            }
            self.pad = true;
        }
        let mut b = [0u8; 65];
        b[1..].copy_from_slice(p);
        self.dev.write(&b).context("NZXT controller didn't take the write")?;
        Ok(())
    }

    /// Asks the controller what is plugged into each channel. It also streams
    /// fan and status reports, so read for a while and pick the reply out.
    /// Tries both report forms, since Windows may want a leading zero.
    fn query_channels(&mut self, count: usize, seen: &mut Vec<u8>) -> Result<Vec<Channel>> {
        let mut q = [0u8; 64];
        q[0] = 0x20;
        q[1] = 0x03;
        for attempt in 0..4 {
            if attempt == 2 {
                self.pad = !self.pad;
            }
            if let Err(e) = self.write(&q) {
                log::warn!("NZXT query write: {e:#}");
                continue;
            }
            let until = std::time::Instant::now() + std::time::Duration::from_millis(1500);
            let mut buf = [0u8; 65];
            while std::time::Instant::now() < until {
                let n = match self.dev.read_timeout(&mut buf, 100) {
                    Ok(n) => n,
                    Err(e) => {
                        log::warn!("NZXT read: {e}");
                        break;
                    }
                };
                if n == 0 {
                    continue;
                }
                if let Some(ch) = find_channel_reply(&buf[..n], count) {
                    return Ok(ch);
                }
                if !seen.contains(&buf[0]) {
                    seen.push(buf[0]);
                }
            }
        }
        bail!("the controller didn't say what is plugged into it")
    }

    fn paint(&mut self, color: Rgb) -> Result<()> {
        let zones: Vec<Vec<Rgb>> = self.channels.iter().map(|c| vec![color; c.leds]).collect();
        self.push_frame(&zones)
    }
}

impl LightDevice for Nzxt {
    fn key(&self) -> String {
        if self.serial.is_empty() {
            format!("nzxt:{:04x}", self.pid)
        } else {
            format!("nzxt:{:04x}:{}", self.pid, self.serial)
        }
    }
    fn name(&self) -> String {
        self.name.to_string()
    }
    fn kind(&self) -> DeviceKind {
        DeviceKind::Nzxt
    }
    fn control(&self) -> Control {
        Control::Stream
    }
    fn detail(&self) -> String {
        if self.guessed {
            return "The controller didn't list what is plugged in, so every channel is set to 60 LEDs (3 F120 RGB Duo fans). Turn off the channels with nothing on them and set the real LED count.".into();
        }
        let parts: Vec<String> = self.channels.iter().map(|c| format!("channel {}: {}", c.index + 1, c.summary())).collect();
        let leds: usize = self.channels.iter().map(|c| c.leds).sum();
        format!("{}. {leds} LEDs.", parts.join(", "))
    }
    fn zones(&self) -> Vec<ZoneInfo> {
        self.channels
            .iter()
            .map(|c| ZoneInfo {
                key: format!("{}:ch{}", self.key(), c.index + 1),
                name: if self.guessed { format!("Channel {}", c.index + 1) } else { format!("Ch {} · {}", c.index + 1, c.summary()) },
                leds: c.leds,
                resizable: self.guessed,
            })
            .collect()
    }
    fn set_zone_leds(&mut self, zone: usize, leds: usize) {
        if let Some(c) = self.channels.get_mut(zone) {
            c.leds = leds.min(120);
        }
    }
    fn push_frame(&mut self, zones: &[Vec<Rgb>]) -> Result<()> {
        let chans: Vec<(usize, usize)> = self.channels.iter().map(|c| (c.index, c.leds)).collect();
        for ((index, leds), colors) in chans.into_iter().zip(zones) {
            let mut colors = colors.clone();
            colors.resize(leds, Rgb::new(0, 0, 0));
            for p in frame_packets(index, &colors) {
                self.write(&p)?;
            }
        }
        Ok(())
    }
    fn release(&mut self, how: ExitBehavior, color: Rgb) -> Result<()> {
        match how {
            ExitBehavior::Off => self.paint(Rgb::new(0, 0, 0)),
            // The built-in effects aren't ported, so the last colour stays
            // until NZXT CAM or another app takes over.
            ExitBehavior::KeepColor | ExitBehavior::HardwareRainbow => self.paint(color),
        }
    }
}

/// Every NZXT RGB controller on USB, plus a note for each one that was seen
/// but couldn't be used.
pub fn open_all(api: &hidapi::HidApi) -> (Vec<Box<dyn LightDevice>>, Vec<String>) {
    let mut out: Vec<Box<dyn LightDevice>> = Vec::new();
    let mut notes = Vec::new();
    let mut pids: Vec<u16> = Vec::new();
    for info in api.device_list().filter(|i| i.vendor_id() == VID) {
        if !pids.contains(&info.product_id()) {
            pids.push(info.product_id());
        }
    }
    for pid in pids {
        let Some(&(_, name, count)) = KNOWN.iter().find(|k| k.0 == pid) else {
            notes.push(format!("NZXT device 1e71:{pid:04x} isn't one ArkSense knows how to light."));
            continue;
        };
        // One controller can show up as more than one HID collection; try each.
        let mut fallback: Option<Nzxt> = None;
        let mut seen: Vec<u8> = Vec::new();
        let mut last_err = String::new();
        let mut done = false;
        for info in api.device_list().filter(|i| i.vendor_id() == VID && i.product_id() == pid) {
            let dev = match info.open_device(api) {
                Ok(d) => d,
                Err(e) => {
                    last_err = format!("couldn't open it ({e})");
                    continue;
                }
            };
            let mut n = Nzxt {
                dev,
                pid,
                name,
                channels: Vec::new(),
                pad: false,
                serial: info.serial_number().unwrap_or_default().trim().to_string(),
                guessed: false,
            };
            match n.query_channels(count, &mut seen) {
                Ok(ch) if ch.is_empty() => {
                    notes.push(format!("{name}: found, but it reports nothing plugged into its RGB channels."));
                    done = true;
                    break;
                }
                Ok(ch) => {
                    n.channels = ch;
                    out.push(Box::new(n));
                    done = true;
                    break;
                }
                Err(e) => {
                    last_err = format!("{e:#}");
                    if fallback.is_none() {
                        fallback = Some(n);
                    }
                }
            }
        }
        if done {
            continue;
        }
        let heard = if seen.is_empty() {
            "It sent nothing back.".to_string()
        } else {
            let h: Vec<String> = seen.iter().map(|b| format!("{b:02x}")).collect();
            format!("It sent other reports ({}) but not the channel list.", h.join(", "))
        };
        log::warn!("{name}: {last_err}. {heard}");
        match fallback {
            // It opened, so drive it with a guessed layout the user can fix.
            Some(mut n) => {
                n.guessed = true;
                n.pad = false;
                n.channels = (0..count).map(|c| Channel { index: c, leds: 60, parts: Vec::new() }).collect();
                out.push(Box::new(n));
            }
            None => notes.push(format!("{name}: {last_err}. Close NZXT CAM and try Rescan.")),
        }
    }
    (out, notes)
}

/// The driver's entry points (see drivers/README.md).
pub fn hooks() -> crate::driver::Hooks {
    crate::driver::Hooks { lights: Some(probe), ..Default::default() }
}

fn probe(ctx: &crate::driver::ProbeCtx) -> crate::driver::Probe<Box<dyn LightDevice>> {
    let mut p = crate::driver::Probe::default();
    let Some(api) = ctx.hid else { return p };
    let (v, notes) = open_all(api);
    p.found = v;
    if p.found.is_empty() && !notes.is_empty() {
        p.missing.push(crate::Missing { name: "NZXT controller".into(), kind: crate::DeviceKind::Nzxt, reason: notes.join(" ") });
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_duo_fans_on_one_channel() {
        let mut r = [0u8; 64];
        r[0] = 0x21;
        r[1] = 0x03;
        r[0x0f] = 0x15;
        r[0x10] = 0x15;
        r[0x11] = 0x15;
        let ch = find_channel_reply(&r, 6).unwrap();
        assert_eq!(ch.len(), 1);
        assert_eq!(ch[0].leds, 60);
        assert_eq!(ch[0].summary(), "3× F120 RGB Duo");
    }

    #[test]
    fn reply_with_report_id_in_front() {
        let mut r = [0u8; 65];
        r[1] = 0x21;
        r[2] = 0x03;
        r[1 + 0x0f] = 0x15;
        assert_eq!(find_channel_reply(&r, 6).unwrap()[0].leds, 20);
        assert!(find_channel_reply(&[0x67, 0x02, 0, 0], 6).is_none());
    }

    #[test]
    fn one_fan_per_channel() {
        let mut r = [0u8; 64];
        r[0x0f] = 0x15;
        r[0x0f + 6] = 0x15;
        r[0x0f + 12] = 0x15;
        let ch = parse_channels(&r, 6);
        assert_eq!(ch.iter().map(|c| c.index).collect::<Vec<_>>(), vec![0, 1, 2]);
        assert!(ch.iter().all(|c| c.leds == 20));
    }

    #[test]
    fn packets_are_grb_in_groups_of_20() {
        let colors = vec![Rgb::new(1, 2, 3); 60];
        let p = frame_packets(2, &colors);
        assert_eq!(p.len(), 4);
        assert_eq!(&p[0][..7], &[0x22, 0x10, 0x04, 0x00, 2, 1, 3]);
        assert_eq!(p[2][1], 0x12);
        assert_eq!(&p[3][..3], &[0x22, 0xa0, 0x04]);
        assert_eq!(p[3][7], 0x28);
    }
}
