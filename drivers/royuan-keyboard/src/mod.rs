//! Keyboards built on ROYUAN controllers, starting with the Attack Shark R85 HE.
//!
//! Protocol facts used here, all from Sharkfin's docs/PROTOCOL.md and
//! docs/BOARDS.md (<https://github.com/dniminenn/sharkfin>, GPL-3.0-or-later).
//! This file is an independent implementation of those facts; no Sharkfin code.
//!
//! * 64-byte HID **feature** reports, report ID 0, on the vendor collection
//!   (usage page 0xFFFF, usage 2; some boards report usage 1).
//! * R85 HE: USB 3151:5029, board id 3123, "gen2" command family, LED flags
//!   7 = fixed colour, 8 = rainbow, brightness 0..4, speed 0..4.
//!   3151:5029 is shared with the R86 HE (ids 3909, 3973), same family.
//! * Checksum `0xFF - (sum & 0xFF)`: over bytes 0..=6 stored at 7 for most
//!   commands, over 0..=7 stored at 8 for SET_LEDPARAM / SET_SLEDPARAM.
//! * Identify `0x8F` -> reply `[0x8F, id u32 LE, ...]`.
//! * SET_LEDPARAM `0x07` / GET `0x87`:
//!   `[op, mode, speed, brightness, (option<<4)|flags, R, G, B, ck8]`.
//!   gen2 speed on the wire is inverted: host 4 (fast) -> wire 0.
//!   White 0xFFFFFF is sent as 0xFAFAFA. RGB below 0x080808 shows as unlit.
//! * SET_SLEDPARAM `0x08` / GET `0x88`: the side light, same layout, speed NOT
//!   inverted, modes 0 off, 1 static, 2 breathing, 3 neon, 4 wave, 5 snake.
//! * Modes on the main backlight: 1 static, 2 breathing, 3 spectrum, 4 wave
//!   (option 0..3 = right/left/down/up).
//! * Never sent: per-key colour (0x0C). It is stored in flash and repeated
//!   uploads stall the USB endpoint until the keyboard is replugged.
//! * Different families reuse opcodes for different registers, so writes are
//!   only sent to boards whose identify id is in [`KNOWN`].

use crate::keyboard::{self, KbInfo, KbLighting, KeyboardOps, Macro, SwitchColumns, SwitchField, SLOTS};
use crate::{Control, DeviceKind, LightDevice, ZoneInfo};
use anyhow::{bail, Context, Result};
use arklight_core::config::ExitBehavior;
use arklight_core::hardware::{HwLighting, HwMode};
use arklight_core::Rgb;
use std::time::{Duration, Instant};

pub const VID: u16 = 0x3151;
pub const REPORT_LEN: usize = 64;

pub const OP_IDENTIFY: u8 = 0x8F;
pub const OP_SET_LED: u8 = 0x07;
pub const OP_GET_LED: u8 = 0x87;
pub const OP_SET_SIDE: u8 = 0x08;
pub const OP_GET_SIDE: u8 = 0x88;

/// Boards this driver is allowed to write to.
pub struct Board {
    pub id: u32,
    pub pid: u16,
    pub name: &'static str,
    pub flag_fixed: u8,
    pub flag_rainbow: u8,
    pub side_light: bool,
}

pub const KNOWN: &[Board] = &[
    Board { id: 3123, pid: 0x5029, name: "Attack Shark R85 HE", flag_fixed: 7, flag_rainbow: 8, side_light: true },
    Board { id: 3909, pid: 0x5029, name: "Attack Shark R86 HE", flag_fixed: 7, flag_rainbow: 8, side_light: true },
    Board { id: 3973, pid: 0x5029, name: "Attack Shark R86 HE", flag_fixed: 7, flag_rainbow: 8, side_light: true },
];

/// Product ids worth probing.
pub const PIDS: &[u16] = &[0x5029];

/// Reports must be at least this far apart (Sharkfin measured ~12 ms).
const MIN_GAP: Duration = Duration::from_millis(15);

pub fn checksum(buf: &[u8], upto: usize) -> u8 {
    let sum: u32 = buf[..=upto].iter().map(|&b| b as u32).sum();
    0xFF - (sum & 0xFF) as u8
}

fn packet7(op: u8, args: &[u8]) -> [u8; REPORT_LEN] {
    let mut b = [0u8; REPORT_LEN];
    b[0] = op;
    b[1..1 + args.len()].copy_from_slice(args);
    b[7] = checksum(&b, 6);
    b
}

pub fn identify_packet() -> [u8; REPORT_LEN] {
    packet7(OP_IDENTIFY, &[])
}

pub fn get_packet(op: u8) -> [u8; REPORT_LEN] {
    packet7(op, &[])
}

/// Board id from an identify reply.
pub fn parse_identify(reply: &[u8]) -> Option<u32> {
    if reply.len() < 5 || reply[0] != OP_IDENTIFY {
        return None;
    }
    // A board that does not know an opcode replays the previous reply; an
    // all-FF or zero id is not a board.
    let id = u32::from_le_bytes([reply[1], reply[2], reply[3], reply[4]]);
    (id != 0 && id != u32::MAX).then_some(id)
}

/// The 7 bytes after the opcode of a LEDPARAM/SLEDPARAM packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedParam {
    pub mode: u8,
    pub speed_wire: u8,
    pub brightness: u8,
    pub option_flags: u8,
    pub rgb: Rgb,
}

impl LedParam {
    pub fn from_reply(reply: &[u8]) -> Option<Self> {
        if reply.len() < 8 {
            return None;
        }
        Some(LedParam {
            mode: reply[1],
            speed_wire: reply[2],
            brightness: reply[3],
            option_flags: reply[4],
            rgb: Rgb::new(reply[5], reply[6], reply[7]),
        })
    }

    pub fn to_packet(&self, op: u8) -> [u8; REPORT_LEN] {
        let mut b = [0u8; REPORT_LEN];
        let c = if self.rgb == Rgb::WHITE { Rgb::new(0xFA, 0xFA, 0xFA) } else { self.rgb };
        b[0] = op;
        b[1] = self.mode;
        b[2] = self.speed_wire;
        b[3] = self.brightness;
        b[4] = self.option_flags;
        b[5] = c.r;
        b[6] = c.g;
        b[7] = c.b;
        b[8] = checksum(&b, 7);
        b
    }
}

/// Main backlight parameters for a built-in effect.
pub fn backlight_param(board: &Board, hw: &HwLighting) -> LedParam {
    let flags = if hw.rainbow { board.flag_rainbow } else { board.flag_fixed };
    let speed_wire = 4 - hw.speed.min(4); // gen2: inverted
    let brightness = hw.brightness.min(4);
    let (mode, option, rgb) = match hw.mode {
        // "Off" as a static black: the backlight-off switch is an options bit
        // whose gen2 layout isn't established, so we don't touch it.
        HwMode::Off => (1, 0, Rgb::BLACK),
        HwMode::Static => (1, 0, hw.color),
        HwMode::Breathing => (2, 0, hw.color),
        HwMode::Spectrum => (3, 0, hw.color),
        HwMode::Wave => (4, 0, hw.color), // option 0 = to the right
    };
    LedParam { mode, speed_wire, brightness, option_flags: (option << 4) | flags, rgb }
}

/// Side light parameters. Speed is not inverted here.
pub fn side_param(board: &Board, hw: &HwLighting) -> LedParam {
    let flags = if hw.rainbow { board.flag_rainbow } else { board.flag_fixed };
    let mode = match hw.mode {
        HwMode::Off => 0,
        HwMode::Static => 1,
        HwMode::Breathing => 2,
        HwMode::Spectrum => 3,
        HwMode::Wave => 4,
    };
    LedParam {
        mode,
        speed_wire: hw.speed.min(4),
        brightness: hw.brightness.min(4),
        option_flags: flags,
        rgb: hw.color,
    }
}

/// Side light following the keys, `offset` steps faster or slower.
pub fn follow_side_param(board: &Board, hw: &HwLighting, offset: i8) -> LedParam {
    let mut p = side_param(board, hw);
    // Only the bar's wave runs fast; its breathing already keeps pace with the
    // keys, so slowing every mode put breathing effects out of step.
    if hw.mode == HwMode::Wave {
        p.speed_wire = (hw.speed.min(4) as i16 + offset as i16).clamp(0, 4) as u8;
    }
    p
}

/// The light bar's own look, from the Keyboard page.
pub fn own_side_param(board: &Board, l: &arklight_core::config::LightBar) -> LedParam {
    let mode = l.mode.min(5);
    // Neon brings its own colours; everything else uses the packet colour.
    let flags = if mode == 3 { board.flag_rainbow } else { board.flag_fixed };
    LedParam { mode, speed_wire: l.speed.min(4), brightness: l.brightness.min(4), option_flags: flags, rgb: l.color }
}

pub fn side_mode_name(mode: u8) -> &'static str {
    ["off", "static", "breathing", "neon", "wave", "snake"].get(mode as usize).copied().unwrap_or("an unknown mode")
}

// ---------------------------------------------------------------------------

pub struct Keyboard {
    dev: hidapi::HidDevice,
    firmware: String,
    last_userpic: Option<Instant>,
    board: &'static Board,
    path: String,
    last_write: Option<Instant>,
    original_main: Option<LedParam>,
    original_side: Option<LedParam>,
    side_enabled: bool,
    /// Its own look, when the light bar doesn't follow the scene.
    side_look: Option<arklight_core::config::LightBar>,
    /// What the keyboard said the light bar is set to, read after each write.
    side_report: Option<LedParam>,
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

    fn send(&mut self, pkt: &[u8; REPORT_LEN]) -> Result<()> {
        self.pace();
        let mut wire = [0u8; REPORT_LEN + 1]; // leading report ID 0
        wire[1..].copy_from_slice(pkt);
        self.dev.send_feature_report(&wire).context("keyboard write")?;
        Ok(())
    }

    fn read(&mut self) -> Result<[u8; REPORT_LEN]> {
        std::thread::sleep(MIN_GAP);
        let mut wire = [0u8; REPORT_LEN + 1];
        let n = self.dev.get_feature_report(&mut wire).context("keyboard read")?;
        let mut out = [0u8; REPORT_LEN];
        if n == REPORT_LEN + 1 {
            out.copy_from_slice(&wire[1..]);
        } else {
            let k = n.min(REPORT_LEN);
            out[..k].copy_from_slice(&wire[..k]);
        }
        Ok(out)
    }

    fn query(&mut self, pkt: &[u8; REPORT_LEN]) -> Result<[u8; REPORT_LEN]> {
        self.send(pkt)?;
        self.read()
    }

    fn read_param(&mut self, op: u8) -> Option<LedParam> {
        let r = self.query(&get_packet(op)).ok()?;
        if r[0] != op {
            return None;
        }
        LedParam::from_reply(&r)
    }

}

impl LightDevice for Keyboard {
    fn key(&self) -> String {
        format!("kbd:{}", self.board.id)
    }
    fn name(&self) -> String {
        self.board.name.to_string()
    }
    fn kind(&self) -> DeviceKind {
        DeviceKind::Keyboard
    }
    fn control(&self) -> Control {
        Control::Hardware
    }
    fn detail(&self) -> String {
        let bar = match (self.side_enabled, self.side_report) {
            (false, _) => ". Light bar left alone".to_string(),
            (true, Some(p)) => format!(". Light bar reports {} #{:02x}{:02x}{:02x}", side_mode_name(p.mode), p.rgb.r, p.rgb.g, p.rgb.b),
            (true, None) => String::new(),
        };
        format!("USB cable, board id {}, built-in effects{bar}", self.board.id)
    }
    fn zones(&self) -> Vec<ZoneInfo> {
        let mut z = vec![ZoneInfo { key: format!("{}:keys", self.key()), name: "Keys".into(), leds: 0, resizable: false }];
        if self.board.side_light {
            z.push(ZoneInfo { key: format!("{}:side", self.key()), name: "Light bar".into(), leds: 0, resizable: false });
        }
        z
    }
    fn set_side_look(&mut self, look: Option<arklight_core::config::LightBar>) {
        self.side_look = look;
    }
    fn set_side_light(&mut self, on: bool) {
        self.side_enabled = on;
    }
    fn keyboard(&mut self) -> Option<&mut dyn KeyboardOps> {
        Some(self)
    }
    fn apply_hardware(&mut self, hw: &HwLighting) -> Result<()> {
        let main = backlight_param(self.board, hw);
        self.send(&main.to_packet(OP_SET_LED))?;
        if self.board.side_light && self.side_enabled {
            let side = match &self.side_look {
                Some(l) if !l.follow_scene => own_side_param(self.board, l),
                Some(l) => follow_side_param(self.board, hw, l.follow_speed_offset),
                None => side_param(self.board, hw),
            };
            self.send(&side.to_packet(OP_SET_SIDE))?;
            // Read it back so the app can show whether the bar took it.
            self.side_report = self.read_param(OP_GET_SIDE);
            if let Some(back) = self.side_report {
                if back.mode != side.mode || back.rgb != side.rgb {
                    log::warn!("{}: light bar wrote mode {} {:?}, reports mode {} {:?}", self.board.name, side.mode, side.rgb, back.mode, back.rgb);
                }
            }
        }
        // Read back once to catch a board that ignored us.
        if let Some(back) = self.read_param(OP_GET_LED) {
            if back.mode != main.mode {
                log::warn!("{}: wrote mode {}, board reports {}", self.board.name, main.mode, back.mode);
            }
        }
        Ok(())
    }
    fn release(&mut self, how: ExitBehavior, color: Rgb) -> Result<()> {
        match how {
            // Put back exactly what the keyboard had before we started.
            ExitBehavior::HardwareRainbow => {
                if let Some(p) = self.original_main {
                    self.send(&p.to_packet(OP_SET_LED))?;
                }
                if let (Some(p), true) = (self.original_side, self.side_enabled) {
                    self.send(&p.to_packet(OP_SET_SIDE))?;
                }
            }
            ExitBehavior::KeepColor => {
                let hw = HwLighting { mode: HwMode::Static, color, rainbow: false, speed: 2, brightness: 4 };
                self.apply_hardware(&hw)?;
            }
            ExitBehavior::Off => {
                let hw = HwLighting { mode: HwMode::Off, color: Rgb::BLACK, rainbow: false, speed: 2, brightness: 1 };
                self.apply_hardware(&hw)?;
            }
        }
        Ok(())
    }
}

/// Open every known keyboard on its settings collection.
/// Why the keyboard isn't in the list, in words for the sidebar.
pub fn missing_reason(api: &hidapi::HidApi, problems: &[String]) -> String {
    if let Some(p) = problems.first() {
        return p.clone();
    }
    let mut pids: Vec<u16> = api.device_list().filter(|i| i.vendor_id() == VID).map(|i| i.product_id()).collect();
    pids.sort_unstable();
    pids.dedup();
    if pids.is_empty() {
        return "Not found. Plug the keyboard in with its USB cable. The 2.4 GHz receiver and Bluetooth don't carry the lighting controls.".into();
    }
    if !pids.iter().any(|p| PIDS.contains(p)) {
        let list: Vec<String> = pids.iter().map(|p| format!("3151:{p:04x}")).collect();
        return format!(
            "Not found on the cable. Windows shows {} from the same maker, which is most likely the 2.4 GHz receiver or another device. Plug the keyboard in with its USB cable.",
            list.join(", ")
        );
    }
    "Found on USB, but Windows didn't list its settings interface. Unplug the cable, plug it back in and press Rescan.".into()
}

/// Opens every supported keyboard. The second list holds the reason for each
/// keyboard that was seen but couldn't be used.
pub fn open_all(api: &hidapi::HidApi) -> Result<(Vec<Box<dyn LightDevice>>, Vec<String>)> {
    let mut out: Vec<Box<dyn LightDevice>> = Vec::new();
    let mut problems = Vec::new();
    let mut seen_ids = Vec::new();
    for info in api.device_list() {
        if info.vendor_id() != VID || !PIDS.contains(&info.product_id()) {
            continue;
        }
        if info.usage_page() != 0xFFFF || !(info.usage() == 1 || info.usage() == 2) {
            continue;
        }
        let path = info.path().to_string_lossy().into_owned();
        let dev = match info.open_device(api) {
            Ok(d) => d,
            Err(e) => {
                log::warn!("keyboard {path}: {e}");
                problems.push(format!("Found on USB but Windows wouldn't open it ({e}). Close the Attack Shark app and press Rescan."));
                continue;
            }
        };
        let mut kb = Keyboard {
            dev,
            firmware: String::new(),
            last_userpic: None,
            board: &KNOWN[0],
            path: path.clone(),
            last_write: None,
            original_main: None,
            original_side: None,
            side_enabled: true,
            side_look: None,
            side_report: None,
        };
        let reply = match kb.query(&identify_packet()) {
            Ok(r) => r,
            Err(e) => {
                log::warn!("keyboard {path}: {e:#}");
                problems.push(format!("Found on USB but it didn't answer ({e:#}). Close the Attack Shark app and press Rescan."));
                continue;
            }
        };
        let Some(id) = parse_identify(&reply) else {
            log::warn!("keyboard {path}: no identify reply");
            problems.push("Found on USB but it didn't say which model it is. Unplug the cable, plug it back in and press Rescan.".into());
            continue;
        };
        let Some(board) = KNOWN.iter().find(|b| b.id == id) else {
            problems.push(format!("A keyboard with board id {id} is plugged in. It isn't one ArkSense has been checked against (the R85 HE is 3123), so nothing is written to it."));
            continue;
        };
        if seen_ids.contains(&id) {
            continue; // same board on a second collection
        }
        seen_ids.push(id);
        kb.board = board;
        // Firmware version: identify bytes 7..9, each nibble a decimal digit.
        let ver = ((reply[8] as u16) << 8) | reply[7] as u16;
        kb.firmware = format!("{ver:x}");
        kb.original_main = kb.read_param(OP_GET_LED);
        if board.side_light {
            kb.original_side = kb.read_param(OP_GET_SIDE);
        }
        log::info!("{} on {} (was {:?})", board.name, kb.path, kb.original_main);
        out.push(Box::new(kb));
    }
    if !out.is_empty() {
        problems.clear();
    }
    Ok((out, problems))
}

// ---------------------------------------------------------------------------
// Keyboard page: keymap, macros, magnetic switches, lighting, per-key colour.

pub const OP_GET_PROFILE: u8 = 0x84;
pub const OP_SET_PROFILE: u8 = 0x04;
pub const OP_GET_KEYMAP: u8 = 0x8A;
pub const OP_SET_KEYMAP: u8 = 0x0A;
pub const OP_GET_MACRO: u8 = 0x8B;
pub const OP_SET_MACRO: u8 = 0x0B;
pub const OP_GET_SWITCH: u8 = 0xE5;
pub const OP_SET_SWITCH: u8 = 0x65;
pub const OP_SET_USERPIC: u8 = 0x0C;
pub const SUBOP_MODE: u8 = 7;

/// A Bit7 packet with extra payload from byte 8.
pub fn packet_with_data(op: u8, args: &[u8], data: &[u8]) -> [u8; REPORT_LEN] {
    let mut b = [0u8; REPORT_LEN];
    b[0] = op;
    b[1..1 + args.len()].copy_from_slice(args);
    let n = data.len().min(REPORT_LEN - 8);
    b[8..8 + n].copy_from_slice(&data[..n]);
    b[7] = checksum(&b, 6);
    b
}

pub fn set_key_packet(profile: u8, slot: u8, entry: [u8; 4]) -> [u8; REPORT_LEN] {
    packet_with_data(OP_SET_KEYMAP, &[profile, slot, 0, 0, 1, 0], &entry)
}

pub fn switch_write_packet(subop: u8, slot: u8, value: u16, last: bool) -> [u8; REPORT_LEN] {
    packet_with_data(OP_SET_SWITCH, &[subop, 0, slot, last as u8], &value.to_le_bytes())
}

pub fn macro_packets(slot: u8, blob: &[u8]) -> Vec<[u8; REPORT_LEN]> {
    let pages: Vec<&[u8]> = blob.chunks(56).collect();
    let n = pages.len();
    pages
        .iter()
        .enumerate()
        .map(|(i, d)| packet_with_data(OP_SET_MACRO, &[slot, i as u8, 56, (i + 1 == n) as u8], d))
        .collect()
}

/// gen2 per-key colour upload: 126 keys x RGB in slot order, 7 pages.
pub fn userpic_packets(colors: &[Rgb]) -> Vec<[u8; REPORT_LEN]> {
    let mut bytes = vec![0u8; 378];
    for (i, c) in colors.iter().take(126).enumerate() {
        let c = if *c == Rgb::WHITE { Rgb::new(0xFA, 0xFA, 0xFA) } else { *c };
        bytes[i * 3..i * 3 + 3].copy_from_slice(&[c.r, c.g, c.b]);
    }
    (0..7u8)
        .map(|p| {
            let start = p as usize * 56;
            let len = if p == 6 { 42 } else { 56 };
            packet_with_data(OP_SET_USERPIC, &[0, 0xFF, p, len as u8, (p == 6) as u8], &bytes[start..start + len])
        })
        .collect()
}

pub fn to_param(board: &Board, l: &KbLighting, side: bool) -> LedParam {
    let flags = if l.rainbow { board.flag_rainbow } else { board.flag_fixed };
    LedParam {
        mode: l.mode,
        speed_wire: if side { l.speed.min(4) } else { 4 - l.speed.min(4) },
        brightness: l.brightness.min(4),
        option_flags: ((l.option & 0x0F) << 4) | flags,
        rgb: l.color,
    }
}

pub fn from_param(board: &Board, p: &LedParam, side: bool) -> KbLighting {
    KbLighting {
        mode: p.mode,
        speed: if side { p.speed_wire.min(4) } else { 4 - p.speed_wire.min(4) },
        brightness: p.brightness,
        option: p.option_flags >> 4,
        rainbow: (p.option_flags & 0x0F) == board.flag_rainbow,
        color: p.rgb,
    }
}

/// Sharkfin: two uploads in 10 s with pages 100 ms apart survived; faster killed the endpoint.
const USERPIC_MIN_GAP: Duration = Duration::from_secs(10);

impl Keyboard {
    fn read_u16_column(&mut self, subop: u8) -> Result<Vec<u16>> {
        let mut v = Vec::with_capacity(SLOTS);
        for page in 0..4u8 {
            let r = self.query(&packet7(OP_GET_SWITCH, &[subop, 1, page]))?;
            for i in 0..32 {
                v.push(u16::from_le_bytes([r[i * 2], r[i * 2 + 1]]));
            }
        }
        Ok(v)
    }

    fn read_u8_column(&mut self, subop: u8) -> Result<Vec<u8>> {
        let mut v = Vec::with_capacity(SLOTS);
        for page in 0..2u8 {
            let r = self.query(&packet7(OP_GET_SWITCH, &[subop, 1, page]))?;
            v.extend_from_slice(&r[..64]);
        }
        Ok(v)
    }

    fn profile(&mut self) -> Result<u8> {
        let r = self.query(&get_packet(OP_GET_PROFILE))?;
        if r[0] != OP_GET_PROFILE {
            bail!("keyboard didn't answer the profile request");
        }
        Ok(r[1])
    }
}

fn check_slot(slot: u8) -> Result<()> {
    if slot as usize >= SLOTS {
        bail!("key slot {slot} is out of range");
    }
    Ok(())
}

impl KeyboardOps for Keyboard {
    fn info(&mut self) -> Result<KbInfo> {
        let profile = self.profile().unwrap_or(0);
        let act = self.read_u16_column(0).unwrap_or_default();
        Ok(KbInfo {
            name: self.board.name.into(),
            board_id: self.board.id,
            firmware: self.firmware.clone(),
            profile,
            profiles: 4,
            mm_per_count: keyboard::guess_scale(&act),
            scale_guessed: true,
            side_light: self.board.side_light,
            simulated: false,
        })
    }

    fn set_profile(&mut self, profile: u8) -> Result<()> {
        if profile > 3 {
            bail!("profile {profile} doesn't exist");
        }
        self.send(&packet7(OP_SET_PROFILE, &[profile]))
    }

    fn read_keymap(&mut self) -> Result<Vec<[u8; 4]>> {
        let profile = self.profile()?;
        let mut out = Vec::with_capacity(SLOTS);
        for page in 0..8u8 {
            let r = self.query(&packet7(OP_GET_KEYMAP, &[profile, 0xFF, page, 0]))?;
            for i in 0..16 {
                out.push([r[i * 4], r[i * 4 + 1], r[i * 4 + 2], r[i * 4 + 3]]);
            }
        }
        Ok(out)
    }

    fn set_keys(&mut self, keys: &[(u8, [u8; 4])]) -> Result<()> {
        let profile = self.profile()?;
        for &(slot, entry) in keys {
            check_slot(slot)?;
            self.send(&set_key_packet(profile, slot, entry))?;
        }
        Ok(())
    }

    fn read_switches(&mut self) -> Result<SwitchColumns> {
        Ok(SwitchColumns {
            actuation: self.read_u16_column(SwitchField::Actuation.subop())?,
            release: self.read_u16_column(SwitchField::Release.subop())?,
            rt_press: self.read_u16_column(SwitchField::RtPress.subop())?,
            rt_release: self.read_u16_column(SwitchField::RtRelease.subop())?,
            bottom_dz: self.read_u16_column(SwitchField::BottomDeadZone.subop())?,
            mode: self.read_u8_column(SUBOP_MODE)?,
        })
    }

    fn write_switches(&mut self, field: SwitchField, keys: &[(u8, u16)]) -> Result<()> {
        // The firmware doesn't bound-check anything, so we do.
        let act = self.read_u16_column(0)?;
        let mm = keyboard::guess_scale(&act);
        let (lo, hi) = field.mm_range();
        for &(slot, v) in keys {
            check_slot(slot)?;
            let m = v as f32 * mm;
            if m < lo - 1e-3 || m > hi + 1e-3 {
                bail!("{m:.2} mm is outside the safe range {lo}-{hi} mm");
            }
        }
        let n = keys.len();
        for (i, &(slot, v)) in keys.iter().enumerate() {
            // `last` only on the final packet: one flash save per edit.
            self.send(&switch_write_packet(field.subop(), slot, v, i + 1 == n))?;
        }
        Ok(())
    }

    fn set_rapid_trigger(&mut self, keys: &[u8], on: bool) -> Result<()> {
        let modes = self.read_u8_column(SUBOP_MODE)?;
        let n = keys.len();
        for (i, &slot) in keys.iter().enumerate() {
            check_slot(slot)?;
            let cur = modes[slot as usize];
            let v = if on { cur | 0x80 } else { cur & 0x7F };
            self.send(&switch_write_packet(SUBOP_MODE, slot, v as u16, i + 1 == n))?;
        }
        Ok(())
    }

    fn read_macro(&mut self, slot: u8) -> Result<Macro> {
        if slot >= keyboard::MACRO_SLOTS {
            bail!("macro slot {slot} doesn't exist");
        }
        let mut blob = Vec::with_capacity(256);
        for page in 0..4u8 {
            let r = self.query(&packet7(OP_GET_MACRO, &[slot, page]))?;
            blob.extend_from_slice(&r);
        }
        Ok(keyboard::decode_macro(&blob))
    }

    fn write_macro(&mut self, slot: u8, m: &Macro) -> Result<()> {
        if slot >= keyboard::MACRO_SLOTS {
            bail!("macro slot {slot} doesn't exist");
        }
        let blob = keyboard::encode_macro(m)?;
        for p in macro_packets(slot, &blob) {
            self.send(&p)?;
        }
        Ok(())
    }

    fn get_lighting(&mut self) -> Result<(KbLighting, Option<KbLighting>)> {
        let main = self.read_param(OP_GET_LED).ok_or_else(|| anyhow::anyhow!("no lighting reply"))?;
        let side = if self.board.side_light { self.read_param(OP_GET_SIDE) } else { None };
        Ok((from_param(self.board, &main, false), side.map(|p| from_param(self.board, &p, true))))
    }

    fn set_lighting(&mut self, main: KbLighting, side: Option<KbLighting>) -> Result<()> {
        if main.mode > 24 {
            bail!("light mode {} isn't one this keyboard has", main.mode);
        }
        self.send(&to_param(self.board, &main, false).to_packet(OP_SET_LED))?;
        if let (Some(s), true) = (side, self.board.side_light) {
            if s.mode > 5 {
                bail!("side light mode {} doesn't exist", s.mode);
            }
            self.send(&to_param(self.board, &s, true).to_packet(OP_SET_SIDE))?;
        }
        Ok(())
    }

    fn upload_per_key(&mut self, colors: &[Rgb]) -> Result<()> {
        if let Some(t) = self.last_userpic {
            let since = t.elapsed();
            if since < USERPIC_MIN_GAP {
                bail!(
                    "wait {} s before sending colours again (fast repeats can lock the keyboard until it's replugged)",
                    (USERPIC_MIN_GAP - since).as_secs() + 1
                );
            }
        }
        for p in userpic_packets(colors) {
            self.send(&p)?;
            std::thread::sleep(Duration::from_millis(100));
        }
        self.last_userpic = Some(Instant::now());
        std::thread::sleep(Duration::from_secs(2));
        // Show it: mode 13, pattern slot 0 in the option nibble.
        let (mut main, _) = self.get_lighting()?;
        if main.mode != 13 || main.option != 0 {
            main.mode = 13;
            main.option = 0;
            self.send(&to_param(self.board, &main, false).to_packet(OP_SET_LED))?;
        }
        Ok(())
    }
}

/// The driver's entry points (see drivers/README.md).
pub fn hooks() -> crate::driver::Hooks {
    crate::driver::Hooks { lights: Some(probe), ..Default::default() }
}

fn probe(ctx: &crate::driver::ProbeCtx) -> crate::driver::Probe<Box<dyn LightDevice>> {
    let mut p = crate::driver::Probe::default();
    let Some(api) = ctx.hid else { return p };
    let problems = match open_all(api) {
        Ok((v, problems)) => {
            p.found = v;
            problems
        }
        Err(e) => vec![format!("{e:#}")],
    };
    // Only list it as missing when something from the same maker is plugged in
    // (the receiver, or the keyboard without its settings interface). On a PC
    // with another keyboard there is nothing to say.
    let same_maker = api.device_list().any(|i| i.vendor_id() == VID);
    if p.found.is_empty() && (same_maker || !problems.is_empty()) {
        p.missing.push(crate::Missing {
            name: "Attack Shark R85 HE".into(),
            kind: crate::DeviceKind::Keyboard,
            reason: missing_reason(api, &problems),
        });
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keymap_and_switch_packets() {
        let p = set_key_packet(1, 33, [0, 0, 0x04, 0]);
        assert_eq!(&p[..7], &[0x0A, 1, 33, 0, 0, 1, 0]);
        assert_eq!(p[7], checksum(&p, 6));
        assert_eq!(&p[8..12], &[0, 0, 0x04, 0]);
        let s = switch_write_packet(0, 12, 0x0123, true);
        assert_eq!(&s[..5], &[0x65, 0, 0, 12, 1]);
        assert_eq!(&s[8..10], &[0x23, 0x01]);
    }

    #[test]
    fn userpic_pages() {
        let p = userpic_packets(&vec![Rgb::new(1, 2, 3); 126]);
        assert_eq!(p.len(), 7);
        assert_eq!(&p[0][..6], &[0x0C, 0, 0xFF, 0, 56, 0]);
        assert_eq!(&p[6][..6], &[0x0C, 0, 0xFF, 6, 42, 1]);
        assert_eq!(&p[0][8..11], &[1, 2, 3]);
    }

    #[test]
    fn macro_pages() {
        let blob = vec![7u8; 100];
        let p = macro_packets(3, &blob);
        assert_eq!(p.len(), 2);
        assert_eq!(&p[0][..5], &[0x0B, 3, 0, 56, 0]);
        assert_eq!(&p[1][..5], &[0x0B, 3, 1, 56, 1]);
    }

    #[test]
    fn lighting_param_roundtrip() {
        let l = KbLighting { mode: 4, speed: 3, brightness: 2, option: 1, rainbow: true, color: Rgb::new(9, 9, 9) };
        let p = to_param(&KNOWN[0], &l, false);
        assert_eq!(p.speed_wire, 1);
        assert_eq!(p.option_flags, 0x18);
        assert_eq!(from_param(&KNOWN[0], &p, false), l);
    }

    #[test]
    fn checksum_matches_doc_formula() {
        let p = identify_packet();
        assert_eq!(p[0], 0x8F);
        assert_eq!(p[7], 0xFF - 0x8F);
        assert!(p[8..].iter().all(|&b| b == 0));
    }

    #[test]
    fn ledparam_layout() {
        let hw = HwLighting { mode: HwMode::Static, color: Rgb::new(10, 20, 30), rainbow: false, speed: 4, brightness: 4 };
        let p = backlight_param(&KNOWN[0], &hw).to_packet(OP_SET_LED);
        assert_eq!(&p[..8], &[0x07, 1, 0, 4, 7, 10, 20, 30]);
        let sum: u32 = p[..8].iter().map(|&b| b as u32).sum();
        assert_eq!(p[8], 0xFF - (sum & 0xFF) as u8);
    }

    #[test]
    fn rainbow_wave_flags_and_speed() {
        let hw = HwLighting { mode: HwMode::Wave, color: Rgb::BLACK, rainbow: true, speed: 0, brightness: 2 };
        let p = backlight_param(&KNOWN[0], &hw);
        assert_eq!(p.mode, 4);
        assert_eq!(p.speed_wire, 4); // slowest
        assert_eq!(p.option_flags, 8);
        let s = side_param(&KNOWN[0], &hw);
        assert_eq!(s.speed_wire, 0); // side light is not inverted
        assert_eq!(follow_side_param(&KNOWN[0], &HwLighting { speed: 3, ..hw }, -2).speed_wire, 1);
        assert_eq!(follow_side_param(&KNOWN[0], &HwLighting { speed: 1, ..hw }, -2).speed_wire, 0);
        let br = HwLighting { mode: HwMode::Breathing, speed: 3, ..hw };
        assert_eq!(follow_side_param(&KNOWN[0], &br, -2).speed_wire, 3); // breathing keeps the keys' speed
        assert_eq!(follow_side_param(&KNOWN[0], &br, -2).mode, 2);
    }

    #[test]
    fn white_is_sent_as_fafafa() {
        let p = LedParam { mode: 1, speed_wire: 0, brightness: 4, option_flags: 7, rgb: Rgb::WHITE }.to_packet(OP_SET_LED);
        assert_eq!(&p[5..8], &[0xFA, 0xFA, 0xFA]);
    }

    #[test]
    fn identify_parsing() {
        let mut r = [0u8; 64];
        r[0] = 0x8F;
        r[1..5].copy_from_slice(&3123u32.to_le_bytes());
        assert_eq!(parse_identify(&r), Some(3123));
        r[0] = 0x87;
        assert_eq!(parse_identify(&r), None);
    }
}
