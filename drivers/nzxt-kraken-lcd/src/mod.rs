//! NZXT Kraken pump screens: a stub.
//!
//! It can't draw yet (see `stub_reason` in driver.toml). What it does: when a
//! Kraken is plugged in, the Displays page says so, so you know ArkSense saw it.
//!
//! To turn this into a real driver, add a `DisplayDevice` that sends frames
//! (the screen is 240 x 240 on most models, 640 x 640 on the 2023 Elite, as
//! liquidctl's user guide lists), set `status` to "untested" in driver.toml and
//! drop `stub_reason`. Please write it from your own captures or a public
//! protocol write-up, not from GPL code.

use crate::driver::{DisplayDevice, Hooks, Probe, ProbeCtx};

pub const NZXT_VID: u16 = 0x1E71;

pub fn hooks() -> Hooks {
    Hooks { displays: Some(probe), ..Default::default() }
}

fn probe(ctx: &ProbeCtx) -> Probe<Box<dyn DisplayDevice>> {
    let mut p: Probe<Box<dyn DisplayDevice>> = Probe::default();
    let Some(api) = ctx.hid else { return p };
    let mut seen: Vec<u16> = Vec::new();
    for d in api.device_list().filter(|d| d.vendor_id() == NZXT_VID) {
        let name = d.product_string().unwrap_or("").to_string();
        if name.to_ascii_lowercase().contains("kraken") && !seen.contains(&d.product_id()) {
            seen.push(d.product_id());
            p.notes.push(format!(
                "{name} found (1e71:{:04x}). If it has a screen, ArkSense can't drive it yet: its driver is a stub.",
                d.product_id()
            ));
        }
    }
    p
}
