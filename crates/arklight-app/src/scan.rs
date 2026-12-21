//! The hardware scan: every USB device that might have lights, and what
//! drives it: ArkSense itself, OpenRGB, or nothing yet. Devices that aren't
//! on USB (RAM, most GPUs) show up through OpenRGB only.

use crate::engine::DeviceView;
use arklight_devices::drivers::{attack_shark_x11 as x11, aula_win60he as aula};
use arklight_devices::{aura, nzxt, royuan, sharkmouse, DeviceKind};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Found {
    pub name: String,
    pub vendor: String,
    /// "1e71:2011", or empty for devices that aren't on USB.
    pub usb_id: String,
    /// "arksense", "openrgb", "maybe" (OpenRGB isn't running, it may know it) or "unsupported".
    pub status: String,
    /// One line on what to do or what drives it.
    pub note: String,
}

/// USB vendors that make RGB gear, so their devices are worth listing.
pub const RGB_VENDORS: &[(u16, &str)] = &[
    (0x0b05, "ASUS"),
    (0x1b1c, "Corsair"),
    (0x1532, "Razer"),
    (0x046d, "Logitech"),
    (0x1038, "SteelSeries"),
    (0x0951, "Kingston / HyperX"),
    (0x03f0, "HP / HyperX"),
    (0x2516, "Cooler Master"),
    (0x0cf2, "ENE (Lian Li)"),
    (0x264a, "Thermaltake"),
    (0x1e71, "NZXT"),
    (0x1462, "MSI"),
    (0x0db0, "MSI"),
    (0x048d, "ITE (Gigabyte RGB Fusion)"),
    (0x1044, "Gigabyte"),
    (0x26ce, "ASRock"),
    (0x3842, "EVGA"),
    (0x2433, "Asetek"),
    (0x3151, "ROYUAN keyboards (Attack Shark, Akko and others)"),
    (0x1d57, "Attack Shark mice"),
    (0x258a, "Sino Wealth keyboards"),
    (0x1ca2, "AULA keyboards"),
    (0x04d9, "Holtek keyboards and mice"),
    (0x0c45, "Microdia keyboards"),
];

fn vendor_name(vid: u16) -> Option<&'static str> {
    RGB_VENDORS.iter().find(|(v, _)| *v == vid).map(|(_, n)| *n)
}

/// Whether one of ArkSense's own drivers is written for this id.
pub fn arksense_driver(vid: u16, pid: u16) -> Option<&'static str> {
    if vid == aura::VID && aura::MAINBOARD_PIDS.contains(&pid) {
        return Some("ASUS Aura motherboard lighting");
    }
    if vid == royuan::VID && royuan::PIDS.contains(&pid) {
        return Some("Attack Shark R85 HE / R86 HE keyboard");
    }
    if vid == nzxt::VID && nzxt::KNOWN.iter().any(|k| k.0 == pid) {
        return Some("NZXT RGB controller");
    }
    if vid == sharkmouse::VID && pid == sharkmouse::PID_WIRED {
        return Some("Attack Shark R1 mouse");
    }
    if vid == sharkmouse::VID && pid == sharkmouse::PID_WIRELESS {
        return Some("Attack Shark receiver: R1 settings on the Mouse page. An X11's light needs its USB cable");
    }
    if vid == x11::VID && pid == x11::PID_WIRED {
        return Some("Attack Shark X11 mouse light");
    }
    if vid == aula::VID && aula::PIDS.contains(&pid) {
        return Some("AULA WIN 60 HE MAX keyboard lighting");
    }
    None
}

fn usb_tag(vid: u16, pid: u16) -> String {
    format!("vid_{vid:04x}&pid_{pid:04x}")
}

pub fn scan(devices: &[DeviceView], openrgb_running: bool) -> Vec<Found> {
    let mut out = Vec::new();
    let openrgb: Vec<&DeviceView> = devices.iter().filter(|d| d.kind == DeviceKind::OpenRgb).collect();
    let mut matched_openrgb = vec![false; openrgb.len()];
    if let Ok(api) = arklight_devices::hidapi::HidApi::new() {
        let mut seen: Vec<(u16, u16)> = Vec::new();
        for info in api.device_list() {
            let (vid, pid) = (info.vendor_id(), info.product_id());
            if seen.contains(&(vid, pid)) {
                continue;
            }
            let vendor_page = info.usage_page() >= 0xFF00;
            let known_vendor = vendor_name(vid);
            if known_vendor.is_none() && !vendor_page {
                continue;
            }
            seen.push((vid, pid));
            let product = info.product_string().unwrap_or_default().trim().to_string();
            let maker = info.manufacturer_string().unwrap_or_default().trim().to_string();
            let name = if !product.is_empty() { product } else { format!("USB device {vid:04x}:{pid:04x}") };
            let vendor = known_vendor.map(str::to_string).unwrap_or(if maker.is_empty() { "Unknown maker".into() } else { maker });
            let tag = usb_tag(vid, pid);
            let (status, note) = if let Some(what) = arksense_driver(vid, pid) {
                ("arksense", format!("ArkSense's own driver: {what}"))
            } else if let Some(i) = openrgb.iter().position(|d| d.location.as_deref().map(|l| l.to_ascii_lowercase().contains(&tag)).unwrap_or(false)) {
                matched_openrgb[i] = true;
                ("openrgb", format!("Through OpenRGB, as {}", openrgb[i].name))
            } else if !openrgb_running && known_vendor.is_some() {
                ("maybe", "OpenRGB may support it. Turn on the built-in OpenRGB in Settings, Setup.".to_string())
            } else if known_vendor.is_some() {
                ("unsupported", "Not supported yet. Copy its details and send them to me to ask for support.".to_string())
            } else {
                ("unsupported", "Not a known lighting device. It may have no lights at all.".to_string())
            };
            out.push(Found { name, vendor, usb_id: format!("{vid:04x}:{pid:04x}"), status: status.into(), note });
        }
    }
    // OpenRGB devices with no USB match: RAM, GPUs and other SMBus devices.
    for (d, m) in openrgb.iter().zip(matched_openrgb) {
        if !m {
            out.push(Found { name: d.name.clone(), vendor: String::new(), usb_id: String::new(), status: "openrgb".into(), note: d.detail.clone() });
        }
    }
    out.sort_by_key(|f| match f.status.as_str() {
        "arksense" => 0,
        "openrgb" => 1,
        "maybe" => 2,
        _ => 3,
    });
    out
}

pub fn demo() -> Vec<Found> {
    let f = |name: &str, vendor: &str, id: &str, status: &str, note: &str| Found { name: name.into(), vendor: vendor.into(), usb_id: id.into(), status: status.into(), note: note.into() };
    vec![
        f("AURA LED Controller", "ASUS", "0b05:18f3", "arksense", "ArkSense's own driver: ASUS Aura motherboard lighting"),
        f("NZXT RGB & Fan Controller", "NZXT", "1e71:2011", "arksense", "ArkSense's own driver: NZXT RGB controller"),
        f("R85 HE", "ROYUAN keyboards (Attack Shark, Akko, others)", "3151:5029", "arksense", "ArkSense's own driver: Attack Shark R85 HE / R86 HE keyboard"),
        f("Aura Compatible RAM", "", "", "openrgb", "RAM through OpenRGB, 8 LEDs"),
        f("Aura Compatible RAM", "", "", "openrgb", "RAM through OpenRGB, 8 LEDs"),
        f("Corsair Lighting Node Core", "Corsair", "1b1c:0c1a", "maybe", "OpenRGB may support it. Turn on the built-in OpenRGB in Settings, Setup."),
        f("USB Receiver", "Logitech", "046d:c547", "unsupported", "Not supported yet. Copy its details and send them to me to ask for support."),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_drivers_are_recognised() {
        assert!(arksense_driver(0x0b05, 0x18f3).is_some());
        assert!(arksense_driver(0x1e71, 0x2011).is_some());
        assert!(arksense_driver(0x3151, 0x5029).is_some());
        assert!(arksense_driver(0x1d57, 0xfa60).is_some());
        assert!(arksense_driver(0x1d57, 0xfa55).is_some());
        assert!(arksense_driver(0x1ca2, 0x1902).is_some());
        assert!(arksense_driver(0x1ca2, 0x1234).is_none());
        assert!(arksense_driver(0x046d, 0xc547).is_none());
    }

    #[test]
    fn usb_tag_matches_openrgb_locations() {
        let loc = r"HID: \\?\hid#vid_1b1c&pid_0c1a&mi_00#7&1".to_ascii_lowercase();
        assert!(loc.contains(&usb_tag(0x1b1c, 0x0c1a)));
    }
}
