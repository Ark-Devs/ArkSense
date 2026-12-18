//! A screen that only exists in ArkSense's window.
//!
//! Turn it on from the Displays page ("Add a test screen"). Its settings,
//! under `drivers."virtual-screen"` in the settings file:
//! `{ "enabled": true, "width": 160, "height": 128, "round": false, "oled": true }`.
//! It's also the smallest possible display driver, so it's a good one to copy.

use crate::driver::{DisplayDevice, DisplayInfo, Hooks, Probe, ProbeCtx, Status};
use anyhow::Result;
use arklight_core::display::Frame;

pub fn hooks() -> Hooks {
    Hooks { displays: Some(probe), ..Default::default() }
}

struct Virtual {
    width: u32,
    height: u32,
    round: bool,
    oled: bool,
}

fn probe(ctx: &ProbeCtx) -> Probe<Box<dyn DisplayDevice>> {
    let mut p: Probe<Box<dyn DisplayDevice>> = Probe::default();
    let s = ctx.settings;
    let on = s["enabled"].as_bool().unwrap_or(false) || (ctx.demo && s["enabled"].as_bool() != Some(false));
    if on {
        let dim = |k: &str, d: u64| s[k].as_u64().unwrap_or(d).clamp(8, 1024) as u32;
        p.found.push(Box::new(Virtual {
            width: dim("width", 160),
            height: dim("height", 128),
            round: s["round"].as_bool().unwrap_or(false),
            oled: s["oled"].as_bool().unwrap_or(true),
        }));
    }
    p
}

impl DisplayDevice for Virtual {
    fn key(&self) -> String {
        "virtual:1".into()
    }
    fn name(&self) -> String {
        "Test screen".into()
    }
    fn info(&self) -> DisplayInfo {
        DisplayInfo {
            width: self.width,
            height: self.height,
            round: self.round,
            oled: self.oled,
            max_fps: 10.0,
            status: Status::Working,
            detail: format!("{} x {}, only shown here", self.width, self.height),
            text_only: false,
        }
    }
    fn push(&mut self, _frame: &Frame) -> Result<()> {
        Ok(()) // the Displays page draws the preview itself
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_unless_asked() {
        let off = serde_json::Value::Null;
        assert!(probe(&ProbeCtx { hid: None, settings: &off, demo: false }).found.is_empty());
        let on = serde_json::json!({"enabled": true, "width": 240, "height": 240, "round": true});
        let p = probe(&ProbeCtx { hid: None, settings: &on, demo: false });
        let i = p.found[0].info();
        assert_eq!((i.width, i.height, i.round), (240, 240, true));
        assert!(crate::driver::by_id("virtual-screen").unwrap().owns_key(&p.found[0].key()));
    }
}
