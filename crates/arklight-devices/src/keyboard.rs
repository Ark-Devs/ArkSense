//! Everything the Keyboard page can do, as one trait, so the real R85 HE and
//! the `--demo` keyboard look the same to the app.
//!
//! Protocol notes (Sharkfin's docs/PROTOCOL.md, reimplemented, no code copied):
//! * Keymap: 128 slots x 4 bytes. Slot = matrix column x 6 + row. gen2 read
//!   `0x8A [profile, 0xFF, page, sublayer]` (8 raw 64-byte pages); write one key
//!   `0x0A [profile, slot, 0, 0, last, sublayer]` with the entry at bytes 8..12.
//! * Entry byte 0: 0x00 key (usage at byte 2), 0x01 mouse, 0x03 consumer (lo, hi
//!   at 2..4), 0x09 macro `[9, mode, index, 0]`, 0x0A special (`[10,1,0,0]` = Fn).
//! * Macros: 50 slots x 256 bytes. Write `0x0B [slot, page, 56, last]`, 56 bytes
//!   at 8. Read `0x8B [slot, page]`, pages 0..3, raw. Blob: u16 LE repeat
//!   count, then events, four zero bytes end it.
//! * Magnetic switches: settings are columns. Read `0xE5 [subop, 1, page]`;
//!   write one `0x65 [subop, 0, slot, last]` value at 8 (lo), 9 (hi). `last`
//!   saves to flash, so it is set only on the final packet of an edit.
//!   Sub-ops: 0 actuation, 1 release, 2 rapid-trigger press step, 3 rapid-trigger
//!   release step, 6 bottom dead zone (u16); 7 key mode (u8, bit 7 = rapid trigger).
//! * Per-key colour: `0x0C`, seven pages into flash, shown by light mode 13.
//!   Rate-limited hard: Sharkfin saw repeated uploads lock the USB endpoint.

use anyhow::{bail, Result};
use arklight_core::Rgb;
use serde::{Deserialize, Serialize};

pub const SLOTS: usize = 128;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KbInfo {
    pub name: String,
    pub board_id: u32,
    pub firmware: String,
    pub profile: u8,
    pub profiles: u8,
    /// Millimetres per switch-setting count.
    pub mm_per_count: f32,
    /// True when the scale was worked out from the values read, not documented for this board.
    pub scale_guessed: bool,
    pub side_light: bool,
    pub simulated: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SwitchColumns {
    pub actuation: Vec<u16>,
    pub release: Vec<u16>,
    pub rt_press: Vec<u16>,
    pub rt_release: Vec<u16>,
    pub bottom_dz: Vec<u16>,
    /// Bit 7 = rapid trigger; bits 0..6 = key kind (0 plain).
    pub mode: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SwitchField {
    Actuation,
    Release,
    RtPress,
    RtRelease,
    BottomDeadZone,
}

impl SwitchField {
    pub fn subop(self) -> u8 {
        match self {
            SwitchField::Actuation => 0,
            SwitchField::Release => 1,
            SwitchField::RtPress => 2,
            SwitchField::RtRelease => 3,
            SwitchField::BottomDeadZone => 6,
        }
    }
    /// Safe range in millimetres. Writes outside it are refused.
    pub fn mm_range(self) -> (f32, f32) {
        match self {
            SwitchField::Actuation | SwitchField::Release => (0.1, 3.4),
            SwitchField::RtPress | SwitchField::RtRelease => (0.05, 2.0),
            SwitchField::BottomDeadZone => (0.0, 1.0),
        }
    }
}

/// Built-in lighting, in the app's own scale (speed and brightness 0..4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KbLighting {
    pub mode: u8,
    pub speed: u8,
    pub brightness: u8,
    /// Direction / variant for modes that have one.
    pub option: u8,
    pub rainbow: bool,
    pub color: Rgb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroEvent {
    /// HID usage (0x04..0xEF) or mouse button 0xF0..0xF4.
    pub code: u8,
    pub down: bool,
    /// Wait after this event, in milliseconds.
    pub delay_ms: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Macro {
    pub repeat: u16,
    pub events: Vec<MacroEvent>,
}

pub const MACRO_SLOTS: u8 = 50;
pub const MACRO_BYTES: usize = 256;

/// Encode as the board stores it. Errors if it doesn't fit in 256 bytes.
pub fn encode_macro(m: &Macro) -> Result<Vec<u8>> {
    let mut b = Vec::with_capacity(64);
    b.extend_from_slice(&m.repeat.max(1).to_le_bytes());
    for e in &m.events {
        let flag = if e.down { 0x80u8 } else { 0 };
        if (1..=127).contains(&e.delay_ms) {
            b.push(e.code);
            b.push(flag | e.delay_ms as u8);
        } else {
            b.push(e.code);
            b.push(flag);
            b.extend_from_slice(&e.delay_ms.to_le_bytes());
        }
    }
    b.extend_from_slice(&[0, 0, 0, 0]);
    if b.len() > MACRO_BYTES {
        bail!("macro is {} bytes; the keyboard holds {MACRO_BYTES}. Remove some steps.", b.len());
    }
    Ok(b)
}

pub fn decode_macro(b: &[u8]) -> Macro {
    if b.len() < 2 {
        return Macro::default();
    }
    let repeat = u16::from_le_bytes([b[0], b[1]]);
    let mut events = Vec::new();
    let mut i = 2;
    while i + 1 < b.len() {
        let code = b[i];
        let f = b[i + 1];
        if code == 0 && f == 0 {
            break; // terminator
        }
        if code == 0xF9 {
            i += 4; // mouse move: not edited here, skipped
            continue;
        }
        let down = f & 0x80 != 0;
        if f & 0x7F == 0 {
            if i + 3 >= b.len() {
                break;
            }
            let delay = u16::from_le_bytes([b[i + 2], b[i + 3]]);
            events.push(MacroEvent { code, down, delay_ms: delay });
            i += 4;
        } else {
            events.push(MacroEvent { code, down, delay_ms: (f & 0x7F) as u16 });
            i += 2;
        }
    }
    Macro { repeat, events }
}

/// Pick the count scale from what the board stores. Defaults on these boards
/// sit near 2.0 mm actuation, so the median tells 0.1 / 0.01 / 0.005 mm apart.
pub fn guess_scale(actuation: &[u16]) -> f32 {
    let mut v: Vec<u16> = actuation.iter().copied().filter(|&x| x > 0).collect();
    if v.is_empty() {
        return 0.01;
    }
    v.sort_unstable();
    let med = v[v.len() / 2] as f32;
    if med < 60.0 {
        0.1
    } else if med < 450.0 {
        0.01
    } else {
        0.005
    }
}

/// One key on the drawn keyboard.
#[derive(Debug, Clone, Serialize)]
pub struct KeyPos {
    pub slot: u8,
    /// Key units from the top-left.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    /// What the key normally does (HID usage), for the demo and for "reset key".
    pub usage: u8,
}

/// R85 HE: 75% layout, 82 keys plus the knob. Matrix columns are a best
/// guess (column x 6 + row) until checked on the board; the Keymap page labels
/// keys from what the board reports, so a wrong guess shows up at once.
pub fn layout_75() -> Vec<KeyPos> {
    // (label usage, width) per row; 0xFF = gap.
    let rows: [&[(u8, f32)]; 6] = [
        &[(0x29, 1.0), (0xFF, 0.25), (0x3A, 1.0), (0x3B, 1.0), (0x3C, 1.0), (0x3D, 1.0), (0xFF, 0.25), (0x3E, 1.0), (0x3F, 1.0), (0x40, 1.0), (0x41, 1.0), (0xFF, 0.25), (0x42, 1.0), (0x43, 1.0), (0x44, 1.0), (0x45, 1.0), (0xFF, 0.25), (0x4C, 1.0)],
        &[(0x35, 1.0), (0x1E, 1.0), (0x1F, 1.0), (0x20, 1.0), (0x21, 1.0), (0x22, 1.0), (0x23, 1.0), (0x24, 1.0), (0x25, 1.0), (0x26, 1.0), (0x27, 1.0), (0x2D, 1.0), (0x2E, 1.0), (0x2A, 2.0), (0xFF, 0.25), (0x4A, 1.0)],
        &[(0x2B, 1.5), (0x14, 1.0), (0x1A, 1.0), (0x08, 1.0), (0x15, 1.0), (0x17, 1.0), (0x1C, 1.0), (0x18, 1.0), (0x0C, 1.0), (0x12, 1.0), (0x13, 1.0), (0x2F, 1.0), (0x30, 1.0), (0x31, 1.5), (0xFF, 0.25), (0x4B, 1.0)],
        &[(0x39, 1.75), (0x04, 1.0), (0x16, 1.0), (0x07, 1.0), (0x09, 1.0), (0x0A, 1.0), (0x0B, 1.0), (0x0D, 1.0), (0x0E, 1.0), (0x0F, 1.0), (0x33, 1.0), (0x34, 1.0), (0x28, 2.25), (0xFF, 0.25), (0x4E, 1.0)],
        &[(0xE1, 2.25), (0x1D, 1.0), (0x1B, 1.0), (0x06, 1.0), (0x19, 1.0), (0x05, 1.0), (0x11, 1.0), (0x10, 1.0), (0x36, 1.0), (0x37, 1.0), (0x38, 1.0), (0xE5, 1.75), (0xFF, 0.25), (0x52, 1.0), (0xFF, 0.0), (0x4D, 1.0)],
        &[(0xE0, 1.25), (0xE3, 1.25), (0xE2, 1.25), (0x2C, 6.25), (0xE6, 1.0), (0xF0, 1.0), (0xE4, 1.0), (0xFF, 0.25), (0x50, 1.0), (0x51, 1.0), (0x4F, 1.0)],
    ];
    let mut out = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        let mut x = 0.0f32;
        let y = if r == 0 { 0.0 } else { r as f32 + 0.25 };
        for &(usage, w) in row.iter() {
            if usage == 0xFF {
                x += w;
                continue;
            }
            // Row 4's arrow sits under row 5's arrows: shift End to the far column.
            let col = ((x + w / 2.0 - 0.5).floor().max(0.0) as usize).min(15);
            let slot = (col * 6 + r) as u8;
            // 0xF0 here stands for the Fn key.
            out.push(KeyPos { slot, x, y, w, usage });
            x += w;
        }
    }
    // Two keys can land on one guessed slot; nudge later ones to a free column.
    let mut used = std::collections::BTreeSet::new();
    for k in out.iter_mut() {
        let mut s = k.slot as usize;
        while used.contains(&s) && s + 6 < SLOTS {
            s += 6;
        }
        used.insert(s);
        k.slot = s as u8;
    }
    out
}

/// Entry for a plain key.
pub fn key_entry(usage: u8) -> [u8; 4] {
    if usage == 0xF0 {
        [0x0A, 1, 0, 0] // Fn
    } else {
        [0, 0, usage, 0]
    }
}

pub trait KeyboardOps: Send {
    fn info(&mut self) -> Result<KbInfo>;
    fn set_profile(&mut self, profile: u8) -> Result<()>;
    /// Base layer of the current profile, 128 entries.
    fn read_keymap(&mut self) -> Result<Vec<[u8; 4]>>;
    fn set_keys(&mut self, keys: &[(u8, [u8; 4])]) -> Result<()>;
    fn read_switches(&mut self) -> Result<SwitchColumns>;
    /// Write one setting for several keys, values in counts.
    fn write_switches(&mut self, field: SwitchField, keys: &[(u8, u16)]) -> Result<()>;
    fn set_rapid_trigger(&mut self, keys: &[u8], on: bool) -> Result<()>;
    fn read_macro(&mut self, slot: u8) -> Result<Macro>;
    fn write_macro(&mut self, slot: u8, m: &Macro) -> Result<()>;
    fn get_lighting(&mut self) -> Result<(KbLighting, Option<KbLighting>)>;
    fn set_lighting(&mut self, main: KbLighting, side: Option<KbLighting>) -> Result<()>;
    /// Per-key colours by slot; shown with light mode 13.
    fn upload_per_key(&mut self, colors: &[Rgb]) -> Result<()>;
}

// ---------------------------------------------------------------------------
// Demo keyboard: same behaviour, kept in memory.

pub struct SimKeyboard {
    profile: u8,
    keymaps: Vec<Vec<[u8; 4]>>,
    switches: SwitchColumns,
    macros: Vec<Macro>,
    main: KbLighting,
    side: KbLighting,
}

impl Default for SimKeyboard {
    fn default() -> Self {
        let mut km = vec![[0u8; 4]; SLOTS];
        for k in layout_75() {
            km[k.slot as usize] = key_entry(k.usage);
        }
        let n = SLOTS;
        let mut sw = SwitchColumns {
            actuation: vec![200; n],
            release: vec![180; n],
            rt_press: vec![30; n],
            rt_release: vec![30; n],
            bottom_dz: vec![30; n],
            mode: vec![0; n],
        };
        // WASD set up for gaming, so the demo heat map shows something.
        for u in [0x1A, 0x04, 0x16, 0x07] {
            if let Some(k) = layout_75().iter().find(|k| k.usage == u) {
                sw.actuation[k.slot as usize] = 40;
                sw.mode[k.slot as usize] = 0x80;
            }
        }
        let mut macros = vec![Macro::default(); MACRO_SLOTS as usize];
        macros[0] = Macro {
            repeat: 1,
            events: vec![
                MacroEvent { code: 0xE0, down: true, delay_ms: 20 },
                MacroEvent { code: 0x06, down: true, delay_ms: 30 },
                MacroEvent { code: 0x06, down: false, delay_ms: 20 },
                MacroEvent { code: 0xE0, down: false, delay_ms: 0 },
            ],
        };
        SimKeyboard {
            profile: 0,
            keymaps: vec![km; 4],
            switches: sw,
            macros,
            main: KbLighting { mode: 4, speed: 2, brightness: 4, option: 0, rainbow: true, color: Rgb::new(0x6C, 0x5C, 0xFF) },
            side: KbLighting { mode: 1, speed: 2, brightness: 4, option: 0, rainbow: false, color: Rgb::new(0x6C, 0x5C, 0xFF) },
        }
    }
}

impl KeyboardOps for SimKeyboard {
    fn info(&mut self) -> Result<KbInfo> {
        Ok(KbInfo {
            name: "Attack Shark R85 HE".into(),
            board_id: 3123,
            firmware: "demo".into(),
            profile: self.profile,
            profiles: 4,
            mm_per_count: 0.01,
            scale_guessed: false,
            side_light: true,
            simulated: true,
        })
    }
    fn set_profile(&mut self, p: u8) -> Result<()> {
        self.profile = p.min(3);
        Ok(())
    }
    fn read_keymap(&mut self) -> Result<Vec<[u8; 4]>> {
        Ok(self.keymaps[self.profile as usize].clone())
    }
    fn set_keys(&mut self, keys: &[(u8, [u8; 4])]) -> Result<()> {
        for &(s, e) in keys {
            self.keymaps[self.profile as usize][s as usize % SLOTS] = e;
        }
        Ok(())
    }
    fn read_switches(&mut self) -> Result<SwitchColumns> {
        Ok(self.switches.clone())
    }
    fn write_switches(&mut self, field: SwitchField, keys: &[(u8, u16)]) -> Result<()> {
        let col = match field {
            SwitchField::Actuation => &mut self.switches.actuation,
            SwitchField::Release => &mut self.switches.release,
            SwitchField::RtPress => &mut self.switches.rt_press,
            SwitchField::RtRelease => &mut self.switches.rt_release,
            SwitchField::BottomDeadZone => &mut self.switches.bottom_dz,
        };
        for &(s, v) in keys {
            col[s as usize % SLOTS] = v;
        }
        Ok(())
    }
    fn set_rapid_trigger(&mut self, keys: &[u8], on: bool) -> Result<()> {
        for &s in keys {
            let m = &mut self.switches.mode[s as usize % SLOTS];
            *m = if on { *m | 0x80 } else { *m & 0x7F };
        }
        Ok(())
    }
    fn read_macro(&mut self, slot: u8) -> Result<Macro> {
        Ok(self.macros.get(slot as usize).cloned().unwrap_or_default())
    }
    fn write_macro(&mut self, slot: u8, m: &Macro) -> Result<()> {
        encode_macro(m)?;
        if let Some(x) = self.macros.get_mut(slot as usize) {
            *x = m.clone();
        }
        Ok(())
    }
    fn get_lighting(&mut self) -> Result<(KbLighting, Option<KbLighting>)> {
        Ok((self.main, Some(self.side)))
    }
    fn set_lighting(&mut self, main: KbLighting, side: Option<KbLighting>) -> Result<()> {
        self.main = main;
        if let Some(s) = side {
            self.side = s;
        }
        Ok(())
    }
    fn upload_per_key(&mut self, _colors: &[Rgb]) -> Result<()> {
        self.main.mode = 13;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_roundtrip_short_and_long_delays() {
        let m = Macro {
            repeat: 3,
            events: vec![
                MacroEvent { code: 0x04, down: true, delay_ms: 20 },
                MacroEvent { code: 0x04, down: false, delay_ms: 500 },
                MacroEvent { code: 0xE1, down: true, delay_ms: 0 },
            ],
        };
        let b = encode_macro(&m).unwrap();
        assert_eq!(&b[..4], &[3, 0, 0x04, 0x80 | 20]);
        assert_eq!(&b[4..8], &[0x04, 0x00, 0xF4, 0x01]);
        assert_eq!(&b[b.len() - 4..], &[0, 0, 0, 0]);
        assert_eq!(decode_macro(&b), m);
    }

    #[test]
    fn macro_too_long_is_refused() {
        let m = Macro { repeat: 1, events: vec![MacroEvent { code: 4, down: true, delay_ms: 1000 }; 70] };
        assert!(encode_macro(&m).is_err());
    }

    #[test]
    fn layout_has_unique_slots() {
        let l = layout_75();
        assert!(l.len() >= 80);
        let mut s: Vec<u8> = l.iter().map(|k| k.slot).collect();
        s.sort();
        s.dedup();
        assert_eq!(s.len(), l.len());
        assert!(l.iter().all(|k| (k.slot as usize) < SLOTS));
    }

    #[test]
    fn scale_guess() {
        assert_eq!(guess_scale(&[200; 80]), 0.01);
        assert_eq!(guess_scale(&[20; 80]), 0.1);
        assert_eq!(guess_scale(&[400 * 2; 80]), 0.005);
    }
}
