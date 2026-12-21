//! Attack Shark R1 mouse settings: six DPI stages, angle snap, ripple control,
//! polling rate, debounce and sleep times.
//!
//! The packet layouts are ported from jlucaso1/attack-shark-r1 (MIT OR Apache-2.0,
//! used here under MIT): <https://github.com/jlucaso1/attack-shark-r1>.
//! The R1 only accepts settings (feature reports on interface 2); it doesn't send
//! them back, so ArkSense remembers what it last sent. Lift-off distance isn't
//! known for this mouse yet.

use anyhow::{bail, Context, Result};

pub const VID: u16 = 0x1d57;
pub const PID_WIRELESS: u16 = 0xfa60;
pub const PID_WIRED: u16 = 0xfa61;
const CONFIG_INTERFACE: i32 = 2;

pub const DPI_MIN: u32 = 100;
pub const DPI_MAX: u32 = 18_000;

/// The R1's code for each DPI from 100 to 18000 in steps of 100.
const DPI_CODES: [u8; 180] = [
    0x02, 0x04, 0x06, 0x09, 0x0b, 0x0e, 0x10, 0x12, 0x15, 0x17, 0x19, 0x1c, 0x1e, 0x20, 0x23, 0x25, 0x27, 0x2a, 0x2c, 0x2f,
    0x31, 0x33, 0x36, 0x38, 0x3a, 0x3d, 0x3f, 0x41, 0x44, 0x46, 0x48, 0x4b, 0x4d, 0x4f, 0x52, 0x54, 0x57, 0x59, 0x5b, 0x5e,
    0x60, 0x62, 0x65, 0x67, 0x69, 0x6c, 0x6e, 0x70, 0x73, 0x75, 0x77, 0x7a, 0x7c, 0x7f, 0x81, 0x83, 0x86, 0x88, 0x8a, 0x8d,
    0x8f, 0x91, 0x94, 0x96, 0x98, 0x9b, 0x9d, 0x9f, 0xa2, 0xa4, 0xa7, 0xa9, 0xab, 0xae, 0xb0, 0xb2, 0xb5, 0xb7, 0xb9, 0xbc,
    0xbe, 0xc0, 0xc3, 0xc5, 0xc7, 0xca, 0xcc, 0xcf, 0xd1, 0xd3, 0xd6, 0xd8, 0xda, 0xdd, 0xdf, 0xe1, 0xe4, 0xe6, 0xe8, 0xeb,
    0x76, 0x77, 0x79, 0x7a, 0x7b, 0x7c, 0x7d, 0x7f, 0x80, 0x81, 0x82, 0x83, 0x84, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x8b, 0x8d,
    0x8e, 0x8f, 0x90, 0x91, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x9a, 0x9b, 0x9c, 0x9d, 0x9e, 0x9f, 0xa1, 0xa2, 0xa3, 0xa4,
    0xa5, 0xa7, 0xa8, 0xa9, 0xaa, 0xab, 0xac, 0xae, 0xaf, 0xb0, 0xb1, 0xb2, 0xb3, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xbb, 0xbc,
    0xbd, 0xbe, 0xbf, 0xc0, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc9, 0xca, 0xcb, 0xcc, 0xcd, 0xcf, 0xd0, 0xd1, 0xd2, 0xd3,
];

pub fn dpi_code(dpi: u32) -> Result<u8> {
    if !(DPI_MIN..=DPI_MAX).contains(&dpi) || dpi % 100 != 0 {
        bail!("DPI must be 100 to 18000 in steps of 100 (got {dpi})");
    }
    Ok(DPI_CODES[(dpi / 100 - 1) as usize])
}

/// Report 0x04: six stages, the active one, angle snap and ripple control.
pub fn dpi_report(dpis: [u32; 6], active: u8, angle_snap: bool, ripple: bool) -> Result<[u8; 56]> {
    if !(1..=6).contains(&active) {
        bail!("active stage must be 1 to 6");
    }
    let mut p: [u8; 56] = [
        0x04, 0x38, 0x01, 0x00, 0x00, 0x3f, 0x00, 0x00, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0xff, 0x00, 0x00, 0x00, 0xff, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0x00, 0x00,
        0xff, 0xff, 0xff, 0x00, 0xff, 0xff, 0x40, 0x00, 0xff, 0xff, 0xff, 0x02, 0x0d, 0x75, 0x00, 0x00, 0x00, 0x00,
    ];
    let mut sum: u16 = 0x0d75;
    let mut high = 0u8;
    for (i, &d) in dpis.iter().enumerate() {
        let code = dpi_code(d)?;
        p[8 + i] = code;
        sum = sum.wrapping_add(code as u16);
        let mid = (10_100..=12_000).contains(&d) as u8;
        p[16 + i] = mid;
        sum = sum.wrapping_add(mid as u16);
        if d > 12_000 {
            high |= 1 << i;
        }
    }
    p[6] = high;
    p[7] = high;
    sum = sum.wrapping_add(high as u16 * 2);
    p[24] = active;
    sum = sum.wrapping_add((active - 1) as u16);
    if ripple {
        p[4] = 1;
        sum = sum.wrapping_add(1);
    }
    if angle_snap {
        p[3] = 1;
        sum = sum.wrapping_add(1);
    }
    p[50..52].copy_from_slice(&sum.to_be_bytes());
    Ok(p)
}

/// Report 0x06: polling rate.
pub fn polling_report(hz: u32) -> Result<[u8; 9]> {
    let code: u16 = match hz {
        125 => 0xf708,
        250 => 0xfb04,
        500 => 0xfd02,
        1000 => 0xfe01,
        _ => bail!("polling rate must be 125, 250, 500 or 1000 Hz"),
    };
    let b = code.to_le_bytes();
    Ok([0x06, 0x09, 0x01, b[0], b[1], 0, 0, 0, 0])
}

/// Report 0x05: sleep after (0.5 to 30 s), deep sleep after (1 to 60 min),
/// debounce (4 to 50 ms, even).
pub fn sleep_report(sleep_s: f32, deep_sleep_min: u8, debounce_ms: u8) -> Result<[u8; 15]> {
    if !(0.5..=30.0).contains(&sleep_s) {
        bail!("sleep must be 0.5 to 30 seconds");
    }
    if !(1..=60).contains(&deep_sleep_min) {
        bail!("deep sleep must be 1 to 60 minutes");
    }
    if !(4..=50).contains(&debounce_ms) || debounce_ms % 2 != 0 {
        bail!("debounce must be an even number from 4 to 50 ms");
    }
    let mut p = [0x05, 0x0f, 0x01, 0x00, 0x03, 0x18, 0x00, 0x00, 0xff, 0x04, 0x02, 0x01, 0x20, 0x00, 0x00];
    p[4] = 0x03 | (deep_sleep_min & 0xf0);
    p[5] = 0x08 | ((deep_sleep_min & 0x0f) << 4);
    p[9] = (sleep_s * 2.0) as u8;
    p[10] = debounce_ms / 2;
    let lo = deep_sleep_min & 0x0f;
    let hi = (deep_sleep_min >> 4) & 0x0f;
    p[12] = (((lo + hi) & 0x0f) << 4).wrapping_add(0x0a).wrapping_add(p[9]).wrapping_add(p[10]);
    Ok(p)
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Found {
    pub name: String,
    pub wired: bool,
    /// On the 2.4 GHz receiver, which the R1 and the X11 share: it may not be an R1.
    pub receiver_shared: bool,
}

/// Is an R1 plugged in (cable or receiver)?
pub fn find(api: &hidapi::HidApi) -> Option<Found> {
    api.device_list()
        .find(|d| d.vendor_id() == VID && (d.product_id() == PID_WIRED || d.product_id() == PID_WIRELESS) && d.interface_number() == CONFIG_INTERFACE)
        .map(|d| {
            let wired = d.product_id() == PID_WIRED;
            // The receiver's id is shared with the X11's receiver, so it can't say which mouse is on it.
            let name = if wired { "Attack Shark R1" } else { "Attack Shark receiver" };
            Found { name: name.into(), wired, receiver_shared: !wired }
        })
}

/// Send every setting. Reports go to the configuration interface as feature
/// reports.
///
/// Windows splits one USB interface into several HID collections, each with
/// its own handle, and only the one whose descriptor holds a report accepts
/// it; the others answer "Incorrect function". So every collection of the R1
/// is tried, the configuration interface's vendor ones first, and the first
/// that takes the first report gets the rest.
pub fn apply(api: &hidapi::HidApi, reports: &[&[u8]]) -> Result<()> {
    let Some(first) = reports.first() else { return Ok(()) };
    let mut cands: Vec<&hidapi::DeviceInfo> = api
        .device_list()
        .filter(|d| d.vendor_id() == VID && (d.product_id() == PID_WIRED || d.product_id() == PID_WIRELESS))
        .collect();
    if cands.is_empty() {
        anyhow::bail!("The Attack Shark R1 isn't connected (cable or receiver)");
    }
    cands.sort_by_key(|d| collection_rank(d.interface_number(), d.usage_page()));
    let mut tried = Vec::new();
    for info in cands {
        let label = format!("interface {} usage page {:04x}:{:x}", info.interface_number(), info.usage_page(), info.usage());
        let dev = match info.open_device(api) {
            Ok(d) => d,
            Err(e) => {
                tried.push(format!("{label}: couldn't open ({e})"));
                continue;
            }
        };
        if let Err(e) = dev.send_feature_report(first) {
            tried.push(format!("{label}: {e}"));
            continue;
        }
        log::info!("R1 settings go through {label}");
        std::thread::sleep(std::time::Duration::from_millis(120));
        for r in &reports[1..] {
            dev.send_feature_report(r).with_context(|| format!("The R1 took the first setting but refused report {:#04x}", r[0]))?;
            // The receiver passes each one over the air; give it a moment.
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
        return Ok(());
    }
    log::warn!("R1: no collection took report {:#04x}: {}", first[0], tried.join("; "));
    anyhow::bail!(
        "None of the R1's {} USB entries took the settings. Close the Attack Shark app if it's open and try again. Details are in arksense.log.",
        tried.len()
    )
}

/// Lower sorts first: the configuration interface, then vendor usage pages.
pub fn collection_rank(interface: i32, usage_page: u16) -> (u8, u8) {
    let iface = if interface == CONFIG_INTERFACE { 0 } else { 1 };
    let vendor = if usage_page >= 0xFF00 { 0 } else { 1 };
    (iface, vendor)
}

/// The driver's entry points (see drivers/README.md). Used by the Mouse page directly; it has no lights for the sync line.
pub fn hooks() -> crate::driver::Hooks {
    crate::driver::Hooks::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_interface_vendor_collection_is_tried_first() {
        let mut v = vec![(0, 0x0001u16), (2, 0x000c), (2, 0xff00), (1, 0xff01)];
        v.sort_by_key(|&(i, u)| collection_rank(i, u));
        assert_eq!(v[0], (2, 0xff00));
        assert_eq!(v[1], (2, 0x000c));
    }

    #[test]
    fn dpi_codes_match_the_reference_driver() {
        assert_eq!(dpi_code(100).unwrap(), 0x02);
        assert_eq!(dpi_code(800).unwrap(), 0x12);
        assert_eq!(dpi_code(1600).unwrap(), 0x25);
        assert_eq!(dpi_code(10_000).unwrap(), 0xeb);
        assert_eq!(dpi_code(10_100).unwrap(), 0x76);
        assert_eq!(dpi_code(18_000).unwrap(), 0xd3);
        assert!(dpi_code(850).is_err());
        assert!(dpi_code(18_100).is_err());
    }

    #[test]
    fn dpi_report_checksum() {
        let p = dpi_report([400, 800, 1600, 3200, 6400, 12_800], 2, false, false).unwrap();
        let codes: u16 = [0x09u16, 0x12, 0x25, 0x4b, 0x96, 0x96].iter().sum();
        let want: u16 = 0x0d75 + codes + 0 /* mid band */ + 2 * 0b10_0000 + 1;
        assert_eq!(u16::from_be_bytes([p[50], p[51]]), want);
        assert_eq!(p[6], 0b10_0000);
        assert_eq!(p[24], 2);
    }

    #[test]
    fn polling_and_sleep_reports() {
        assert_eq!(polling_report(1000).unwrap(), [0x06, 0x09, 0x01, 0x01, 0xfe, 0, 0, 0, 0]);
        assert!(polling_report(2000).is_err());
        let s = sleep_report(1.0, 10, 8).unwrap();
        assert_eq!((s[9], s[10]), (2, 4));
        assert_eq!(s[12], ((10 & 0x0f) << 4) + 0x0a + 2 + 4);
        assert!(sleep_report(1.0, 10, 7).is_err());
    }
}
