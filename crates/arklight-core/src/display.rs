//! Screens: pump LCDs, motherboard OLEDs, LED matrices.
//!
//! A display driver only has to show a [`Frame`]. Everything else lives here, so
//! every screen gets the same choices: a clock, any sensor reading, your own
//! text, or the lighting scene, plus burn-in care for OLED panels.
//!
//! Burn-in care, because a static picture on an OLED wears the same pixels
//! every hour it's shown:
//! * **Pixel shift** moves the whole picture a few pixels every minute.
//! * **Drift** keeps the content slowly gliding around the screen, bouncing off
//!   the edges, so no pixel shows the same thing for long.
//! * **Sleep** blanks the screen after a while with no keyboard or mouse input.
//!
//! None of this can undo burn-in a panel already has; it slows down new wear.

use crate::color::Rgb;
use crate::effect::{Effect, Inputs};
use serde::{Deserialize, Serialize};

/// One picture for a screen, row by row from the top left.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<Rgb>,
}

impl Frame {
    pub fn new(width: u32, height: u32, fill: Rgb) -> Self {
        Frame { width, height, pixels: vec![fill; (width * height) as usize] }
    }

    pub fn get(&self, x: u32, y: u32) -> Rgb {
        self.pixels[(y * self.width + x) as usize]
    }

    pub fn set(&mut self, x: i64, y: i64, c: Rgb) {
        if x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height {
            let i = (y as u32 * self.width + x as u32) as usize;
            self.pixels[i] = c;
        }
    }

    /// Smaller copy for previews: nearest pixel, keeps the aspect ratio.
    pub fn scaled_to_fit(&self, max_side: u32) -> Frame {
        let big = self.width.max(self.height);
        if big <= max_side || max_side == 0 {
            return self.clone();
        }
        let w = (self.width * max_side / big).max(1);
        let h = (self.height * max_side / big).max(1);
        let mut out = Frame::new(w, h, Rgb::BLACK);
        for y in 0..h {
            for x in 0..w {
                out.pixels[(y * w + x) as usize] = self.get(x * self.width / w, y * self.height / h);
            }
        }
        out
    }

    /// RGB bytes, 3 per pixel.
    pub fn rgb_bytes(&self) -> Vec<u8> {
        self.pixels.iter().flat_map(|c| [c.r, c.g, c.b]).collect()
    }
}

/// What a screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScreenContent {
    #[default]
    Clock,
    /// One sensor reading, chosen from the Sensors page.
    Sensor,
    /// Your own words. Long text scrolls.
    Text,
    /// The lighting scene, drawn across the screen.
    Scene,
    Off,
}

/// Settings for one screen, keyed by the screen's key in the settings file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplaySettings {
    pub enabled: bool,
    pub content: ScreenContent,
    pub text: String,
    /// Reading id from the Sensors page.
    pub sensor: String,
    /// 24-hour clock.
    pub h24: bool,
    pub show_seconds: bool,
    pub color: Rgb,
    pub background: Rgb,
    /// 0..1.
    pub brightness: f32,
    /// 0, 90, 180 or 270 degrees clockwise.
    pub rotation: u16,
    /// Burn-in care: move the picture a few pixels every minute.
    pub pixel_shift: bool,
    /// Burn-in care: content glides around the screen.
    pub drift: bool,
    /// Blank the screen after this many minutes with no input. 0 never sleeps.
    pub sleep_after_min: u32,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        DisplaySettings {
            enabled: true,
            content: ScreenContent::Clock,
            text: "ArkSense".into(),
            sensor: String::new(),
            h24: true,
            show_seconds: false,
            color: Rgb::new(0x6C, 0x5C, 0xFF),
            background: Rgb::BLACK,
            brightness: 0.8,
            rotation: 0,
            pixel_shift: true,
            drift: false,
            sleep_after_min: 0,
        }
    }
}

impl DisplaySettings {
    /// What a new OLED screen starts with: burn-in care on.
    pub fn for_oled() -> Self {
        DisplaySettings { drift: true, pixel_shift: true, sleep_after_min: 10, ..Default::default() }
    }
}

/// A sensor reading, ready to draw.
#[derive(Debug, Clone, Default)]
pub struct Reading {
    pub label: String,
    pub value: f64,
    pub unit: String,
}

/// What the screen needs from the rest of the app.
#[derive(Debug, Clone, Default)]
pub struct ScreenInputs {
    /// Seconds since ArkSense started.
    pub t: f32,
    /// Local time: hours, minutes, seconds.
    pub clock: (u8, u8, u8),
    pub reading: Option<Reading>,
    /// The lighting scene and its live inputs, for Scene.
    pub effect: Option<(Effect, Inputs)>,
    /// Seconds since the last keyboard or mouse input.
    pub idle_s: f32,
}

/// Draws one frame for a `width` x `height` screen.
pub fn render(width: u32, height: u32, round: bool, s: &DisplaySettings, inp: &ScreenInputs) -> Frame {
    let black = Frame::new(width, height, Rgb::BLACK);
    if !s.enabled || s.content == ScreenContent::Off || width == 0 || height == 0 {
        return black;
    }
    if s.sleep_after_min > 0 && inp.idle_s >= s.sleep_after_min as f32 * 60.0 {
        return black;
    }
    // Draw upright, then turn to the screen's rotation.
    let sideways = s.rotation % 180 == 90;
    let (lw, lh) = if sideways { (height, width) } else { (width, height) };
    let mut f = Frame::new(lw, lh, s.background);

    match s.content {
        ScreenContent::Scene => draw_scene(&mut f, inp),
        ScreenContent::Off => {}
        _ => {
            let lines = text_lines(s, inp);
            draw_text_block(&mut f, &lines, s, inp, round);
        }
    }
    if s.pixel_shift {
        f = shift(&f, inp.t, s.background);
    }
    let mut out = rotate(&f, s.rotation);
    let b = s.brightness.clamp(0.0, 1.0);
    let (cx, cy, r2) = (width as f32 / 2.0, height as f32 / 2.0, (width.min(height) as f32 / 2.0).powi(2));
    for y in 0..height {
        for x in 0..width {
            let i = (y * width + x) as usize;
            let outside = round && {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - cy;
                dx * dx + dy * dy > r2
            };
            out.pixels[i] = if outside { Rgb::BLACK } else { out.pixels[i].scale(b) };
        }
    }
    out
}

/// Lines of text for the clock, sensor and text modes. The last line is the big one.
fn text_lines(s: &DisplaySettings, inp: &ScreenInputs) -> Vec<String> {
    match s.content {
        ScreenContent::Clock => {
            let (h, m, sec) = inp.clock;
            let (h, ampm) = if s.h24 {
                (h, "")
            } else {
                let h12 = if h % 12 == 0 { 12 } else { h % 12 };
                (h12, if h < 12 { " AM" } else { " PM" })
            };
            let time = if s.show_seconds { format!("{h:02}:{m:02}:{sec:02}") } else { format!("{h:02}:{m:02}") };
            if ampm.is_empty() {
                vec![time]
            } else {
                vec![ampm.trim().to_string(), time]
            }
        }
        ScreenContent::Sensor => match &inp.reading {
            Some(r) => {
                let v = if r.value.abs() >= 100.0 || r.unit == "RPM" { format!("{:.0}", r.value) } else { format!("{:.1}", r.value) };
                let unit = r.unit.clone();
                vec![r.label.clone(), format!("{v}{}{unit}", if unit.starts_with('°') || unit == "%" { "" } else { " " })]
            }
            None => vec!["Pick a sensor".into()],
        },
        ScreenContent::Text => vec![if s.text.trim().is_empty() { " ".into() } else { s.text.clone() }],
        _ => vec![],
    }
}

/// For screens that draw their own text (a label over a value): what to show.
/// Off and sleep give two empty strings.
pub fn text_for(s: &DisplaySettings, inp: &ScreenInputs) -> (String, String) {
    if !s.enabled || s.content == ScreenContent::Off || (s.sleep_after_min > 0 && inp.idle_s >= s.sleep_after_min as f32 * 60.0) {
        return (String::new(), String::new());
    }
    match s.content {
        ScreenContent::Scene => ("ArkSense".into(), String::new()),
        ScreenContent::Text => (String::new(), s.text.clone()),
        ScreenContent::Clock => {
            let l = text_lines(s, inp);
            let time = l.last().cloned().unwrap_or_default();
            let label = if l.len() > 1 { format!("Time {}", l[0]) } else { "Time".into() };
            (label, time)
        }
        _ => {
            let mut l = text_lines(s, inp);
            let value = l.pop().unwrap_or_default();
            (l.pop().unwrap_or_default(), value)
        }
    }
}

fn draw_scene(f: &mut Frame, inp: &ScreenInputs) {
    let Some((effect, ei)) = &inp.effect else { return };
    let (w, h) = (f.width, f.height);
    // A diagonal sweep, so a wave crosses the screen like it crosses the PC.
    let mut cols = Vec::with_capacity((w + h) as usize);
    for i in 0..(w + h) {
        cols.push(effect.sample(ei, i as f32 / (w + h).max(1) as f32));
    }
    for y in 0..h {
        for x in 0..w {
            f.pixels[(y * w + x) as usize] = cols[(x + y) as usize];
        }
    }
}

/// Width in pixels of `text` at scale 1 (5 px glyphs, 1 px gaps).
pub fn text_width(text: &str) -> u32 {
    let n = text.chars().count() as u32;
    if n == 0 {
        0
    } else {
        n * 6 - 1
    }
}

fn draw_text_block(f: &mut Frame, lines: &[String], s: &DisplaySettings, inp: &ScreenInputs, round: bool) {
    let (w, h) = (f.width as i64, f.height as i64);
    // Round screens: keep text inside the circle's middle square.
    let usable = |side: i64| if round { (side as f32 * 0.68) as i64 } else { side * 92 / 100 };
    let (aw, ah) = (usable(w).max(5), usable(h).max(7));
    let n = lines.len().max(1) as i64;
    // Each line gets the biggest whole-number scale that fits; the last line can be twice the others.
    let mut scales: Vec<i64> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let fit_w = (aw / text_width(l).max(1) as i64).max(1);
            let share = if n == 1 { ah } else if i + 1 == lines.len() { ah * 2 / (n + 1) } else { ah / (n + 1) };
            fit_w.min((share / 8).max(1))
        })
        .collect();
    if lines.len() > 1 {
        // Labels no bigger than the value under them.
        let last = *scales.last().unwrap();
        for sc in scales.iter_mut().take(lines.len() - 1) {
            *sc = (*sc).min(last);
        }
    }
    let gap = |sc: i64| (sc * 3).max(2);
    let block_h: i64 = scales.iter().map(|sc| sc * 7).sum::<i64>() + scales.iter().skip(1).map(|sc| gap(*sc)).sum::<i64>();
    let block_w: i64 = lines.iter().zip(&scales).map(|(l, sc)| (text_width(l) as i64 * sc).min(w)).max().unwrap_or(0);

    // Where the block sits: centred, or gliding around for burn-in care.
    let free_x = (w - block_w).max(0);
    let free_y = (h - block_h).max(0);
    let (mut x0, mut y0) = (free_x / 2, free_y / 2);
    if s.drift {
        x0 = (bounce(inp.t / 41.0) * free_x as f32) as i64;
        y0 = (bounce(inp.t / 29.0 + 0.37) * free_y as f32) as i64;
    }
    let mut y = y0;
    for (i, (line, sc)) in lines.iter().zip(&scales).enumerate() {
        if i > 0 {
            y += gap(*sc);
        }
        let lw = text_width(line) as i64 * sc;
        let x = if lw > w {
            // Too long for the screen: scroll it.
            let span = lw + w / 2;
            w - ((inp.t * 30.0 * *sc as f32) as i64 % (span + w))
        } else if s.drift {
            x0 + (block_w - lw) / 2
        } else {
            (w - lw) / 2
        };
        draw_text(f, line, x, y, *sc, s.color);
        y += sc * 7;
    }
}

/// 0..1..0 triangle wave, period 1.
fn bounce(x: f32) -> f32 {
    let p = x.rem_euclid(1.0);
    if p < 0.5 {
        p * 2.0
    } else {
        2.0 - p * 2.0
    }
}

/// Moves the picture by up to 2 px (more on big screens), to a new spot each minute.
fn shift(f: &Frame, t: f32, fill: Rgb) -> Frame {
    const SPOTS: [(i64, i64); 9] = [(0, 0), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
    let step = ((f.width.max(f.height) / 120).max(1) * 2) as i64;
    let (dx, dy) = SPOTS[(t / 60.0) as usize % SPOTS.len()];
    let (dx, dy) = (dx * step / 2, dy * step / 2);
    let mut out = Frame::new(f.width, f.height, fill);
    for y in 0..f.height as i64 {
        for x in 0..f.width as i64 {
            let (sx, sy) = (x - dx, y - dy);
            if sx >= 0 && sy >= 0 && sx < f.width as i64 && sy < f.height as i64 {
                out.pixels[(y as u32 * f.width + x as u32) as usize] = f.get(sx as u32, sy as u32);
            }
        }
    }
    out
}

/// Turns an upright picture clockwise by 0, 90, 180 or 270 degrees.
fn rotate(f: &Frame, deg: u16) -> Frame {
    match deg % 360 {
        90 => {
            let mut o = Frame::new(f.height, f.width, Rgb::BLACK);
            for y in 0..f.height {
                for x in 0..f.width {
                    o.pixels[(x * o.width + (f.height - 1 - y)) as usize] = f.get(x, y);
                }
            }
            o
        }
        180 => {
            let mut o = f.clone();
            o.pixels.reverse();
            o
        }
        270 => {
            let mut o = Frame::new(f.height, f.width, Rgb::BLACK);
            for y in 0..f.height {
                for x in 0..f.width {
                    o.pixels[((f.width - 1 - x) * o.width + y) as usize] = f.get(x, y);
                }
            }
            o
        }
        _ => f.clone(),
    }
}

pub fn draw_text(f: &mut Frame, text: &str, x: i64, y: i64, scale: i64, color: Rgb) {
    let mut cx = x;
    for ch in text.chars() {
        let g = glyph(ch);
        for (row, bits) in g.iter().enumerate() {
            for col in 0..5 {
                if bits & (0x10 >> col) != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            f.set(cx + col * scale + sx, y + row as i64 * scale + sy, color);
                        }
                    }
                }
            }
        }
        cx += 6 * scale;
        if cx > f.width as i64 {
            break;
        }
    }
}

/// A 5x7 pixel font: rows from the top, the left pixel is 0x10. Letters are
/// drawn in capitals.
pub fn glyph(c: char) -> [u8; 7] {
    let c = c.to_ascii_uppercase();
    match c {
        ' ' => [0; 7],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0A],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x11, 0x0A, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '.' => [0, 0, 0, 0, 0, 0x0C, 0x0C],
        ',' => [0, 0, 0, 0, 0x0C, 0x04, 0x08],
        ':' => [0, 0x0C, 0x0C, 0, 0x0C, 0x0C, 0],
        ';' => [0, 0x0C, 0x0C, 0, 0x0C, 0x04, 0x08],
        '-' => [0, 0, 0, 0x1F, 0, 0, 0],
        '+' => [0, 0x04, 0x04, 0x1F, 0x04, 0x04, 0],
        '%' => [0x18, 0x19, 0x02, 0x04, 0x08, 0x13, 0x03],
        '/' => [0, 0x01, 0x02, 0x04, 0x08, 0x10, 0],
        '°' => [0x0C, 0x12, 0x12, 0x0C, 0, 0, 0],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0, 0x04],
        '?' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0, 0x04],
        '\'' => [0x0C, 0x04, 0x08, 0, 0, 0, 0],
        '"' => [0x0A, 0x0A, 0x0A, 0, 0, 0, 0],
        '#' => [0x0A, 0x0A, 0x1F, 0x0A, 0x1F, 0x0A, 0x0A],
        '_' => [0, 0, 0, 0, 0, 0, 0x1F],
        '=' => [0, 0, 0x1F, 0, 0x1F, 0, 0],
        '<' => [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02],
        '>' => [0x08, 0x04, 0x02, 0x01, 0x02, 0x04, 0x08],
        '*' => [0, 0x04, 0x15, 0x0E, 0x15, 0x04, 0],
        '&' => [0x0C, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0D],
        '@' => [0x0E, 0x11, 0x01, 0x0D, 0x15, 0x15, 0x0E],
        _ => [0x0E, 0x11, 0x01, 0x02, 0x04, 0, 0x04],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(f: &Frame) -> usize {
        f.pixels.iter().filter(|c| **c != Rgb::BLACK).count()
    }

    #[test]
    fn clock_draws_and_fits() {
        let s = DisplaySettings { pixel_shift: false, ..Default::default() };
        let inp = ScreenInputs { clock: (9, 41, 7), ..Default::default() };
        let f = render(160, 128, false, &s, &inp);
        assert_eq!(f.pixels.len(), 160 * 128);
        assert!(lit(&f) > 100);
        // Nothing drawn in the outer columns: it's centred with a margin.
        for y in 0..128 {
            assert_eq!(f.get(0, y), Rgb::BLACK);
            assert_eq!(f.get(159, y), Rgb::BLACK);
        }
    }

    #[test]
    fn off_sleep_and_round() {
        let mut s = DisplaySettings { content: ScreenContent::Off, ..Default::default() };
        assert_eq!(lit(&render(64, 64, false, &s, &ScreenInputs::default())), 0);
        s.content = ScreenContent::Clock;
        s.sleep_after_min = 1;
        let idle = ScreenInputs { idle_s: 61.0, ..Default::default() };
        assert_eq!(lit(&render(64, 64, false, &s, &idle)), 0);
        // Round screens keep their corners dark, even with a coloured background.
        let s = DisplaySettings { background: Rgb::new(10, 20, 30), ..Default::default() };
        let f = render(240, 240, true, &s, &ScreenInputs::default());
        assert_eq!(f.get(0, 0), Rgb::BLACK);
        assert_ne!(f.get(120, 2), Rgb::BLACK);
    }

    #[test]
    fn rotation_swaps_and_turns() {
        let mut f = Frame::new(3, 2, Rgb::BLACK);
        f.set(0, 0, Rgb::WHITE);
        let r = rotate(&f, 90);
        assert_eq!((r.width, r.height), (2, 3));
        assert_eq!(r.get(1, 0), Rgb::WHITE);
        let r = rotate(&f, 270);
        assert_eq!(r.get(0, 2), Rgb::WHITE);
        assert_eq!(rotate(&f, 180).get(2, 1), Rgb::WHITE);
    }

    #[test]
    fn drift_and_shift_move_the_picture() {
        let s = DisplaySettings { drift: true, pixel_shift: false, ..Default::default() };
        let a = render(128, 64, false, &s, &ScreenInputs { t: 0.0, ..Default::default() });
        let b = render(128, 64, false, &s, &ScreenInputs { t: 10.0, ..Default::default() });
        assert_ne!(a, b);
        let s = DisplaySettings { pixel_shift: true, ..Default::default() };
        let a = render(128, 64, false, &s, &ScreenInputs { t: 0.0, ..Default::default() });
        let b = render(128, 64, false, &s, &ScreenInputs { t: 61.0, ..Default::default() });
        assert_ne!(a, b);
        assert_eq!(lit(&a), lit(&b));
    }

    #[test]
    fn sensor_and_scene() {
        let s = DisplaySettings { content: ScreenContent::Sensor, pixel_shift: false, ..Default::default() };
        let inp = ScreenInputs { reading: Some(Reading { label: "CPU".into(), value: 47.31, unit: "°C".into() }), ..Default::default() };
        assert_eq!(text_lines(&s, &inp), vec!["CPU".to_string(), "47.3°C".to_string()]);
        assert!(lit(&render(128, 64, false, &s, &inp)) > 50);
        let s = DisplaySettings { content: ScreenContent::Scene, ..Default::default() };
        let inp = ScreenInputs { effect: Some((Effect::default(), Inputs::default())), ..Default::default() };
        assert!(lit(&render(32, 16, false, &s, &inp)) > 400);
    }

    #[test]
    fn long_text_scrolls() {
        let s = DisplaySettings { content: ScreenContent::Text, text: "A long line that can't fit on a tiny screen".into(), pixel_shift: false, ..Default::default() };
        let a = render(32, 8, false, &s, &ScreenInputs { t: 0.0, ..Default::default() });
        let b = render(32, 8, false, &s, &ScreenInputs { t: 1.0, ..Default::default() });
        assert_ne!(a, b);
    }

    #[test]
    fn text_for_label_and_value() {
        let s = DisplaySettings { content: ScreenContent::Sensor, ..Default::default() };
        let inp = ScreenInputs { reading: Some(Reading { label: "CPU".into(), value: 51.0, unit: "°C".into() }), ..Default::default() };
        assert_eq!(text_for(&s, &inp), ("CPU".to_string(), "51.0°C".to_string()));
        let s = DisplaySettings { content: ScreenContent::Clock, ..Default::default() };
        assert_eq!(text_for(&s, &ScreenInputs { clock: (7, 5, 0), ..Default::default() }), ("Time".to_string(), "07:05".to_string()));
        let s = DisplaySettings { content: ScreenContent::Off, ..Default::default() };
        assert_eq!(text_for(&s, &ScreenInputs::default()), (String::new(), String::new()));
    }

    #[test]
    fn preview_scaling() {
        let f = Frame::new(640, 640, Rgb::WHITE);
        let p = f.scaled_to_fit(160);
        assert_eq!((p.width, p.height), (160, 160));
        assert_eq!(f.rgb_bytes().len(), 640 * 640 * 3);
    }
}
