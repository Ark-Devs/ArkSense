//! ASUS ROG LiveDash OLED: a stub.
//!
//! It can't draw yet (see `stub_reason` in driver.toml). When an ASUS USB
//! device that names itself LiveDash or OLED is plugged in, the Displays page
//! says so and shows its USB ids, which is the first thing a driver needs.
//!
//! On boards where the Aura controller also runs the OLED, LiveDash shares a USB
//! device with the `asus-aura-usb` driver. A real driver here must then talk to
//! a different HID collection or report id, and must not claim the Aura ids in
//! driver.toml (the build refuses two drivers owning one USB id).

use crate::driver::{DisplayDevice, Hooks, Probe, ProbeCtx};

pub const ASUS_VID: u16 = 0x0B05;

pub fn hooks() -> Hooks {
    Hooks { displays: Some(probe), ..Default::default() }
}

fn probe(ctx: &ProbeCtx) -> Probe<Box<dyn DisplayDevice>> {
    let mut p: Probe<Box<dyn DisplayDevice>> = Probe::default();
    let Some(api) = ctx.hid else { return p };
    let mut seen: Vec<u16> = Vec::new();
    for d in api.device_list().filter(|d| d.vendor_id() == ASUS_VID) {
        let name = d.product_string().unwrap_or("").to_string();
        let l = name.to_ascii_lowercase();
        if (l.contains("livedash") || l.contains("oled")) && !seen.contains(&d.product_id()) {
            seen.push(d.product_id());
            p.notes.push(format!(
                "{name} found (0b05:{:04x}, usage page {:04x}). ArkSense can't draw on LiveDash yet: its driver is a stub.",
                d.product_id(),
                d.usage_page()
            ));
        }
    }
    p
}
