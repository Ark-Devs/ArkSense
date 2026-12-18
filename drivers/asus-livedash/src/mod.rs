//! ASUS ROG LiveDash OLEDs.
//!
//! ASUS has never published the LiveDash protocol. Two boards' versions have
//! been worked out in the open from USB captures, and this driver speaks both:
//!
//! * **ROG Strix X299-E Gaming II** (`0b05:1872`, 128 x 32, one colour).
//!   Facts from openlivedash's `PROTOCOL.md` by a13ssandr0
//!   (<https://github.com/a13ssandr0/openlivedash>), tested there on the real
//!   board. HID reports of 65 bytes with report id `0xEC`:
//!   `EC 51 04` turns on image mode, then each frame is a 512-byte
//!   framebuffer in 9 chunks `EC 60 <offset hi> <offset lo> <len> <data>`
//!   (offsets 0, 60, ... 480; the last chunk is 32 bytes and has 0x80 in the
//!   high offset byte). Byte `page * 32 + row` holds columns `page * 8 ..
//!   page * 8 + 7`, the leftmost in bit 7. `EC 51 02` hands the screen back to
//!   its own hardware monitor. No code was copied: openlivedash has no licence.
//! * **ROG Maximus Z690 Extreme** (`0b05:1a21`, the chip shared with the
//!   AniMe Matrix). Facts from Polylux (MIT, <https://github.com/vladulus/polylux>),
//!   tested there on the real board: `EC 51 09` selects text mode, then
//!   `EC 53 00` + an 18-byte label at byte 3 + a 44-byte value at byte 21
//!   (counting the report id as byte 0) shows two lines the screen draws itself.
//!
//! Every other ASUS board, the Maximus XII Extreme included, uses a LiveDash
//! nobody has documented yet. This driver doesn't write to those: it only
//! lists them (see [`asus_usb_report`]) so that someone with the board can
//! capture Armoury Crate's traffic and add the protocol here.

use crate::driver::{DisplayDevice, DisplayInfo, Hooks, Probe, ProbeCtx, Status};
use anyhow::{bail, Context, Result};
use arklight_core::display::Frame;

pub const ASUS_VID: u16 = 0x0B05;
pub const PID_X299_E_II: u16 = 0x1872;
pub const PID_Z690_EXTREME: u16 = 0x1A21;
const REPORT: u8 = 0xEC;
const LEN: usize = 65;

pub fn hooks() -> Hooks {
    Hooks { displays: Some(probe), ..Default::default() }
}

fn packet(head: &[u8]) -> [u8; LEN] {
    let mut p = [0u8; LEN];
    p[0] = REPORT;
    p[1..1 + head.len()].copy_from_slice(head);
    p
}

/// 128 x 32, one bit per pixel, in the X299-E II's page order. A pixel is lit
/// when it's brighter than half.
pub fn pack_128x32(frame: &Frame) -> [u8; 512] {
    let mut fb = [0u8; 512];
    for y in 0..32u32.min(frame.height) {
        for x in 0..128u32.min(frame.width) {
            let c = frame.get(x, y);
            let luma = (c.r as u32 * 299 + c.g as u32 * 587 + c.b as u32 * 114) / 1000;
            if luma >= 128 {
                let page = (x / 8) as usize;
                fb[page * 32 + y as usize] |= 0x80 >> (x % 8);
            }
        }
    }
    fb
}

/// The 9 `EC 60` chunks that carry one framebuffer.
pub fn chunks_128x32(fb: &[u8; 512]) -> Vec<[u8; LEN]> {
    let mut out = Vec::with_capacity(9);
    let mut off = 0usize;
    while off < 512 {
        let len = (512 - off).min(60);
        let last = off + len == 512;
        let hi = ((off >> 8) as u8 & 0x7F) | if last { 0x80 } else { 0 };
        let mut p = packet(&[0x60, hi, off as u8, len as u8]);
        p[5..5 + len].copy_from_slice(&fb[off..off + len]);
        out.push(p);
        off += len;
    }
    out
}

/// `EC 53 00` text packet for the Z690 Extreme: label up to 18 bytes, value up to 44.
pub fn text_packet_z690(label: &str, value: &str) -> [u8; LEN] {
    let mut p = packet(&[0x53, 0x00]);
    let l = label.to_uppercase();
    let v = value.to_uppercase();
    let lb = &l.as_bytes()[..l.len().min(18)];
    let vb = &v.as_bytes()[..v.len().min(44)];
    p[3..3 + lb.len()].copy_from_slice(lb);
    p[21..21 + vb.len()].copy_from_slice(vb);
    p
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    X299,
    Z690,
}

struct LiveDash {
    dev: hidapi::HidDevice,
    pid: u16,
    kind: Kind,
    armed: bool,
    last_text: Option<(String, String)>,
}

impl LiveDash {
    fn write(&self, p: &[u8; LEN]) -> Result<()> {
        let n = self.dev.write(p).context("LiveDash didn't take the report")?;
        if n == 0 {
            bail!("LiveDash took 0 bytes");
        }
        Ok(())
    }
}

/// The HID interface to talk on: the vendor-defined one, else the first.
fn pick(api: &hidapi::HidApi, pid: u16) -> Option<&hidapi::DeviceInfo> {
    let all: Vec<_> = api.device_list().filter(|d| d.vendor_id() == ASUS_VID && d.product_id() == pid).collect();
    all.iter().copied().find(|d| d.usage_page() >= 0xFF00).or_else(|| all.first().copied())
}

fn probe(ctx: &ProbeCtx) -> Probe<Box<dyn DisplayDevice>> {
    let mut p: Probe<Box<dyn DisplayDevice>> = Probe::default();
    let Some(api) = ctx.hid else { return p };
    for (pid, kind) in [(PID_X299_E_II, Kind::X299), (PID_Z690_EXTREME, Kind::Z690)] {
        let Some(info) = pick(api, pid) else { continue };
        match info.open_device(api) {
            Ok(dev) => p.found.push(Box::new(LiveDash { dev, pid, kind, armed: false, last_text: None })),
            Err(e) => p.notes.push(format!("LiveDash 0b05:{pid:04x} is there but couldn't be opened ({e}). Close Armoury Crate and press Look again.")),
        }
    }
    // A board with a LiveDash this driver can't speak yet: say so, so the
    // owner knows it was seen.
    let mut seen: Vec<u16> = Vec::new();
    for d in api.device_list().filter(|d| d.vendor_id() == ASUS_VID) {
        let pid = d.product_id();
        let name = d.product_string().unwrap_or("").to_string();
        let l = name.to_ascii_lowercase();
        if pid != PID_X299_E_II && pid != PID_Z690_EXTREME && (l.contains("livedash") || l.contains("oled")) && !seen.contains(&pid) {
            seen.push(pid);
            p.notes.push(format!(
                "{name} found (0b05:{pid:04x}). Its LiveDash protocol isn't known yet, so ArkSense leaves it alone. \"Copy ASUS USB details\" lists what's needed to add it."
            ));
        }
    }
    p
}

impl DisplayDevice for LiveDash {
    fn key(&self) -> String {
        format!("livedash:{:04x}", self.pid)
    }
    fn name(&self) -> String {
        "LiveDash OLED".into()
    }
    fn info(&self) -> DisplayInfo {
        match self.kind {
            Kind::X299 => DisplayInfo {
                width: 128,
                height: 32,
                round: false,
                oled: true,
                max_fps: 20.0,
                status: Status::Untested,
                detail: "ROG Strix X299-E Gaming II, 128 x 32, one colour".into(),
                text_only: false,
            },
            Kind::Z690 => DisplayInfo {
                width: 256,
                height: 64,
                round: false,
                oled: true,
                max_fps: 2.0,
                status: Status::Untested,
                detail: "ROG Maximus Z690 Extreme, text drawn by the screen".into(),
                text_only: true,
            },
        }
    }
    fn push(&mut self, frame: &Frame) -> Result<()> {
        if self.kind != Kind::X299 {
            return Ok(());
        }
        if !self.armed {
            self.write(&packet(&[0x51, 0x04]))?;
            self.armed = true;
        }
        for c in chunks_128x32(&pack_128x32(frame)) {
            self.write(&c)?;
        }
        Ok(())
    }
    fn push_text(&mut self, label: &str, value: &str) -> Result<()> {
        if self.kind != Kind::Z690 {
            return Ok(());
        }
        let t = (label.to_string(), value.to_string());
        if self.last_text.as_ref() == Some(&t) {
            return Ok(());
        }
        if !self.armed {
            self.write(&packet(&[0x51, 0x09]))?;
            self.armed = true;
        }
        self.write(&text_packet_z690(label, value))?;
        self.last_text = Some(t);
        Ok(())
    }
    fn release(&mut self) -> Result<()> {
        if self.kind == Kind::X299 && self.armed {
            // Back to the screen's own hardware monitor.
            self.write(&packet(&[0x51, 0x02]))?;
        }
        Ok(())
    }
}

/// Every ASUS USB HID interface, with its report descriptor, as plain text.
/// Read-only: it opens each interface to read its descriptor and writes nothing.
pub fn asus_usb_report(api: &hidapi::HidApi) -> String {
    let mut out = String::from("ArkSense ASUS USB report (read-only)\n");
    let mut n = 0;
    for d in api.device_list().filter(|d| d.vendor_id() == ASUS_VID) {
        n += 1;
        out.push_str(&format!(
            "\n0b05:{:04x}  \"{}\"  maker \"{}\"  release {:04x}\n  interface {}  usage page {:04x}  usage {:04x}\n",
            d.product_id(),
            d.product_string().unwrap_or(""),
            d.manufacturer_string().unwrap_or(""),
            d.release_number(),
            d.interface_number(),
            d.usage_page(),
            d.usage(),
        ));
        match d.open_device(api) {
            Ok(dev) => {
                let mut buf = [0u8; 4096];
                match dev.get_report_descriptor(&mut buf) {
                    Ok(len) => {
                        out.push_str(&format!("  report descriptor ({len} bytes):\n"));
                        for line in buf[..len].chunks(32) {
                            out.push_str("    ");
                            out.push_str(&line.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" "));
                            out.push('\n');
                        }
                    }
                    Err(e) => out.push_str(&format!("  report descriptor: not readable ({e})\n")),
                }
            }
            Err(e) => out.push_str(&format!("  couldn't open: {e}\n")),
        }
    }
    if n == 0 {
        out.push_str("\nNo ASUS USB HID devices found.\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use arklight_core::Rgb;

    #[test]
    fn framebuffer_layout_matches_the_x299_notes() {
        let mut f = Frame::new(128, 32, Rgb::BLACK);
        f.set(0, 0, Rgb::WHITE); // page 0, row 0, bit 7
        f.set(9, 3, Rgb::WHITE); // page 1, row 3, bit 6
        f.set(127, 31, Rgb::WHITE); // page 15, row 31, bit 0
        let fb = pack_128x32(&f);
        assert_eq!(fb[0], 0x80);
        assert_eq!(fb[32 + 3], 0x40);
        assert_eq!(fb[15 * 32 + 31], 0x01);
        assert_eq!(fb.iter().map(|b| b.count_ones()).sum::<u32>(), 3);
    }

    #[test]
    fn nine_chunks_with_the_last_marked() {
        let fb = [0xAAu8; 512];
        let c = chunks_128x32(&fb);
        assert_eq!(c.len(), 9);
        assert_eq!(&c[0][..5], &[0xEC, 0x60, 0x00, 0, 60]);
        assert_eq!(&c[4][..5], &[0xEC, 0x60, 0x00, 240, 60]);
        assert_eq!(&c[5][..5], &[0xEC, 0x60, 0x01, (300 & 0xFF) as u8, 60]);
        assert_eq!(&c[8][..5], &[0xEC, 0x60, 0x81, (480 & 0xFF) as u8, 32]);
        assert_eq!(c[8][5 + 31], 0xAA);
        assert_eq!(c[8][5 + 32], 0);
        assert!(c.iter().all(|p| p.len() == 65));
    }

    #[test]
    fn z690_text_offsets() {
        let p = text_packet_z690("cpu temp.", "47.0 C");
        assert_eq!(&p[..3], &[0xEC, 0x53, 0x00]);
        assert_eq!(&p[3..12], b"CPU TEMP.");
        assert_eq!(&p[21..27], b"47.0 C");
        let long = text_packet_z690(&"x".repeat(40), &"y".repeat(80));
        assert_eq!(long[3 + 17], b'X');
        assert_eq!(long[21], b'Y');
        assert_eq!(long[64], b'Y');
        assert_eq!(long.len(), 65);
    }
}
