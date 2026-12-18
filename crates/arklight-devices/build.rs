//! Finds every driver under `drivers/` and builds the driver list.
//!
//! Each driver is one folder: `drivers/<id>/driver.toml` plus `drivers/<id>/src/mod.rs`.
//! Nothing else in the code base needs editing to add one. The build stops with
//! a clear message when two drivers would clash, so contributors can't step on
//! each other:
//!
//! * the folder name must equal `id`, and ids may only use a-z, 0-9 and single dashes;
//! * every `key_prefix` (the start of each device key and settings key) is unique;
//! * no two drivers claim the same USB vendor:product id.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    id: String,
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    authors: Vec<String>,
    /// working, untested, experimental or stub.
    status: String,
    #[serde(default)]
    tested_on: String,
    /// Why a stub can't do its job yet, and what would unblock it.
    #[serde(default)]
    stub_reason: String,
    /// lights, display, keyboard, mouse, fans.
    #[serde(default)]
    provides: Vec<String>,
    #[serde(default)]
    key_prefix: Option<String>,
    #[serde(default = "default_priority")]
    priority: i64,
    /// "vvvv:pppp" pairs in hex.
    #[serde(default)]
    usb: Vec<String>,
    /// Screen size for display drivers, when the hardware has a fixed one.
    #[serde(default)]
    screen: Option<Screen>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Screen {
    width: u32,
    height: u32,
    #[serde(default)]
    round: bool,
}

fn default_priority() -> i64 {
    100
}

const STATUSES: &[&str] = &["working", "untested", "experimental", "stub"];
const PROVIDES: &[&str] = &["lights", "display", "keyboard", "mouse", "fans"];

fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 48
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-')
        && !s.contains("--")
        && s.as_bytes()[0].is_ascii_lowercase()
}

fn parse_usb(s: &str) -> Option<(u16, u16)> {
    let (v, p) = s.split_once(':')?;
    if v.len() != 4 || p.len() != 4 {
        return None;
    }
    Some((u16::from_str_radix(v, 16).ok()?, u16::from_str_radix(p, 16).ok()?))
}

fn lit(s: &str) -> String {
    format!("{s:?}")
}

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let drivers_dir = manifest_dir.join("../../drivers");
    let drivers_dir = drivers_dir.canonicalize().unwrap_or_else(|_| panic!("no drivers folder at {}", drivers_dir.display()));
    // Windows' canonical form starts with \\?\, which #[path] doesn't need.
    let drivers_dir = PathBuf::from(drivers_dir.to_string_lossy().trim_start_matches(r"\\?\").to_string());
    println!("cargo:rerun-if-changed={}", drivers_dir.display());

    let mut errors: Vec<String> = Vec::new();
    let mut found: Vec<(Manifest, PathBuf)> = Vec::new();
    let mut entries: Vec<_> = std::fs::read_dir(&drivers_dir).unwrap().flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let path = e.path();
        if !path.is_dir() {
            continue;
        }
        let folder = e.file_name().to_string_lossy().to_string();
        if folder.starts_with('.') || folder.starts_with('_') {
            continue; // _template and hidden folders aren't drivers
        }
        let toml_path = path.join("driver.toml");
        println!("cargo:rerun-if-changed={}", toml_path.display());
        let text = match std::fs::read_to_string(&toml_path) {
            Ok(t) => t,
            Err(_) => {
                errors.push(format!("drivers/{folder}: no driver.toml"));
                continue;
            }
        };
        let m: Manifest = match toml::from_str(&text) {
            Ok(m) => m,
            Err(err) => {
                errors.push(format!("drivers/{folder}/driver.toml: {err}"));
                continue;
            }
        };
        if !valid_id(&m.id) {
            errors.push(format!("drivers/{folder}: id {:?} may only use a-z, 0-9 and single dashes, starting with a letter", m.id));
        }
        if m.id != folder {
            errors.push(format!("drivers/{folder}: the folder must be named after the id ({:?})", m.id));
        }
        if !STATUSES.contains(&m.status.as_str()) {
            errors.push(format!("drivers/{folder}: status must be one of {STATUSES:?}"));
        }
        if m.status == "stub" && m.stub_reason.trim().is_empty() {
            errors.push(format!("drivers/{folder}: a stub needs a stub_reason saying what's missing"));
        }
        for p in &m.provides {
            if !PROVIDES.contains(&p.as_str()) {
                errors.push(format!("drivers/{folder}: provides {p:?} isn't one of {PROVIDES:?}"));
            }
        }
        if !path.join("src/mod.rs").is_file() {
            errors.push(format!("drivers/{folder}: no src/mod.rs"));
        }
        found.push((m, path));
    }

    let mut prefixes: BTreeMap<String, String> = BTreeMap::new();
    let mut usb: BTreeMap<(u16, u16), String> = BTreeMap::new();
    for (m, _) in &found {
        let prefix = m.key_prefix.clone().unwrap_or_else(|| m.id.clone());
        if prefix.is_empty() || prefix.contains(':') || prefix.contains(char::is_whitespace) {
            errors.push(format!("{}: key_prefix {prefix:?} can't be empty or hold ':' or spaces", m.id));
        }
        if let Some(other) = prefixes.insert(prefix.clone(), m.id.clone()) {
            errors.push(format!("{} and {} both use key_prefix {prefix:?}; pick another", other, m.id));
        }
        for u in &m.usb {
            match parse_usb(u) {
                Some(pair) => {
                    if let Some(other) = usb.insert(pair, m.id.clone()) {
                        if other != m.id {
                            errors.push(format!("{} and {} both claim USB device {u}; only one driver may own it", other, m.id));
                        }
                    }
                }
                None => errors.push(format!("{}: usb entry {u:?} must look like \"0b05:18f3\"", m.id)),
            }
        }
    }
    if !errors.is_empty() {
        panic!("\n\nDriver folder problems:\n  - {}\n\nSee drivers/README.md.\n", errors.join("\n  - "));
    }

    found.sort_by(|a, b| a.0.priority.cmp(&b.0.priority).then(a.0.id.cmp(&b.0.id)));
    let mut out = String::new();
    out.push_str("// Generated by build.rs from drivers/*/driver.toml. Don't edit.\n");
    out.push_str("/// Every driver folder under `drivers/`, as its own module.\npub mod drivers {\n");
    for (m, path) in &found {
        let module = m.id.replace('-', "_");
        let file = path.join("src/mod.rs");
        writeln!(out, "    #[path = {}]\n    pub mod {module};", lit(&file.to_string_lossy())).unwrap();
    }
    out.push_str("}\n\n/// The driver list, in priority order.\npub static REGISTRY: &[crate::driver::DriverEntry] = &[\n");
    for (m, _) in &found {
        let module = m.id.replace('-', "_");
        let prefix = m.key_prefix.clone().unwrap_or_else(|| m.id.clone());
        let status = match m.status.as_str() {
            "working" => "Working",
            "experimental" => "Experimental",
            "stub" => "Stub",
            _ => "Untested",
        };
        let usb: Vec<String> = m.usb.iter().filter_map(|u| parse_usb(u)).map(|(v, p)| format!("(0x{v:04x}, 0x{p:04x})")).collect();
        let provides: Vec<String> = m.provides.iter().map(|p| lit(p)).collect();
        let authors: Vec<String> = m.authors.iter().map(|p| lit(p)).collect();
        let screen = match &m.screen {
            Some(s) => format!("Some(({}, {}, {}))", s.width, s.height, s.round),
            None => "None".into(),
        };
        writeln!(
            out,
            "    crate::driver::DriverEntry {{ id: {}, name: {}, description: {}, authors: &[{}], status: crate::driver::Status::{status}, tested_on: {}, stub_reason: {}, provides: &[{}], key_prefix: {}, usb: &[{}], screen: {screen}, hooks: drivers::{module}::hooks }},",
            lit(&m.id),
            lit(&m.name),
            lit(&m.description),
            authors.join(", "),
            lit(&m.tested_on),
            lit(&m.stub_reason),
            provides.join(", "),
            lit(&prefix),
            usb.join(", "),
        )
        .unwrap();
    }
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("registry.rs");
    std::fs::write(dest, out).unwrap();
}
