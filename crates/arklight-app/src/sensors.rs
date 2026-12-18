//! Every sensor reading ArkSense can find, in one list: the board's fan chip
//! (through fanctl), NVIDIA graphics cards (NVML, part of the driver), and, when
//! they're running, LibreHardwareMonitor's web server and HWiNFO's shared memory.
//! ArkSense reads those two programs' published data; it includes none of their
//! code. A one-second loop collects it all, keeps two minutes of history per
//! reading and writes the CSV log when one is running.

use crate::fans::FanShared;
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub static DEMO: AtomicBool = AtomicBool::new(false);
const HISTORY: usize = 120;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Reading {
    /// Stable id, used for names, hiding, logging and fan curves.
    pub id: String,
    /// Where it came from: "Fan chip", "NVIDIA", "LibreHardwareMonitor", "HWiNFO".
    pub source: String,
    /// The part it belongs to, e.g. "Intel Core i9-10900K".
    pub device: String,
    pub label: String,
    /// temperature, voltage, fan, current, power, clock, load, data or other.
    pub kind: String,
    pub value: f64,
    pub unit: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SourceStatus {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct LogView {
    pub active: bool,
    pub path: Option<String>,
    pub interval_s: u32,
    pub rows: u64,
    pub columns: usize,
}

struct LogState {
    file: std::io::BufWriter<std::fs::File>,
    path: PathBuf,
    ids: Vec<String>,
    interval: Duration,
    last: Option<Instant>,
    rows: u64,
}

#[derive(Default)]
pub struct SensorHub {
    pub readings: Mutex<Vec<Reading>>,
    pub history: Mutex<HashMap<String, VecDeque<f32>>>,
    pub minmax: Mutex<HashMap<String, (f64, f64)>>,
    pub sources: Mutex<Vec<SourceStatus>>,
    log: Mutex<Option<LogState>>,
    last_path: Mutex<Option<PathBuf>>,
    pub stop: AtomicBool,
}

pub type Hub = Arc<SensorHub>;

pub fn logs_dir() -> PathBuf {
    arklight_core::config::data_dir().join("logs")
}

impl SensorHub {
    pub fn value(&self, id: &str) -> Option<f64> {
        self.readings.lock().ok()?.iter().find(|r| r.id == id).map(|r| r.value)
    }

    /// The name the user sees for a reading: their own name, else its label.
    pub fn label_of(&self, id: &str, cfg: &arklight_core::config::Config) -> String {
        if let Some(l) = cfg.sensors.get(id).and_then(|p| p.label.clone()) {
            return l;
        }
        self.readings
            .lock()
            .ok()
            .and_then(|r| r.iter().find(|r| r.id == id).map(|r| format!("{} ({})", r.label, r.device)))
            .unwrap_or_else(|| id.to_string())
    }

    pub fn log_view(&self) -> LogView {
        let g = self.log.lock().unwrap_or_else(|e| e.into_inner());
        match g.as_ref() {
            Some(l) => LogView {
                active: true,
                path: Some(l.path.display().to_string()),
                interval_s: l.interval.as_secs() as u32,
                rows: l.rows,
                columns: l.ids.len(),
            },
            None => LogView {
                active: false,
                path: self.last_path.lock().ok().and_then(|p| p.as_ref().map(|p| p.display().to_string())),
                ..Default::default()
            },
        }
    }

    /// Start a CSV log of these readings. Columns are fixed when it starts.
    pub fn start_log(&self, ids: Vec<String>, interval_s: u32) -> Result<String, String> {
        if ids.is_empty() {
            return Err("Pick at least one sensor to log.".into());
        }
        let dir = logs_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let path = dir.join(format!("sensors-{}.csv", stamp(now).replace([':', ' '], "-")));
        let file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
        let mut file = std::io::BufWriter::new(file);
        let readings = self.readings.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut head = vec!["time_utc".to_string(), "seconds".to_string()];
        for id in &ids {
            let col = readings
                .iter()
                .find(|r| &r.id == id)
                .map(|r| format!("{} {} [{}]", r.device, r.label, r.unit))
                .unwrap_or_else(|| id.clone());
            head.push(csv(&col));
        }
        writeln!(file, "{}", head.join(",")).map_err(|e| e.to_string())?;
        let shown = path.display().to_string();
        *self.log.lock().unwrap_or_else(|e| e.into_inner()) = Some(LogState {
            file,
            path: path.clone(),
            ids,
            interval: Duration::from_secs(interval_s.clamp(1, 3600) as u64),
            last: None,
            rows: 0,
        });
        *self.last_path.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
        Ok(shown)
    }

    pub fn stop_log(&self) -> Option<String> {
        let mut g = self.log.lock().unwrap_or_else(|e| e.into_inner());
        let l = g.take()?;
        let mut f = l.file;
        let _ = f.flush();
        Some(l.path.display().to_string())
    }

    fn write_log(&self, started: Instant) {
        let mut g = self.log.lock().unwrap_or_else(|e| e.into_inner());
        let Some(l) = g.as_mut() else { return };
        if l.last.is_some_and(|t| t.elapsed() + Duration::from_millis(150) < l.interval) {
            return;
        }
        l.last = Some(Instant::now());
        let readings = self.readings.lock().unwrap_or_else(|e| e.into_inner());
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let mut row = vec![stamp(now), format!("{:.0}", started.elapsed().as_secs_f64())];
        for id in &l.ids {
            row.push(readings.iter().find(|r| &r.id == id).map(|r| format!("{:.3}", r.value)).unwrap_or_default());
        }
        if writeln!(l.file, "{}", row.join(",")).is_ok() {
            l.rows += 1;
            let _ = l.file.flush();
        }
    }

    fn publish(&self, mut list: Vec<Reading>, sources: Vec<SourceStatus>) {
        list.sort_by(|a, b| (&a.source, &a.device, kind_order(&a.kind), &a.label).cmp(&(&b.source, &b.device, kind_order(&b.kind), &b.label)));
        {
            let mut h = self.history.lock().unwrap_or_else(|e| e.into_inner());
            let mut mm = self.minmax.lock().unwrap_or_else(|e| e.into_inner());
            for r in &list {
                let q = h.entry(r.id.clone()).or_default();
                q.push_back(r.value as f32);
                while q.len() > HISTORY {
                    q.pop_front();
                }
                let e = mm.entry(r.id.clone()).or_insert((r.value, r.value));
                e.0 = e.0.min(r.value);
                e.1 = e.1.max(r.value);
            }
        }
        *self.readings.lock().unwrap_or_else(|e| e.into_inner()) = list;
        *self.sources.lock().unwrap_or_else(|e| e.into_inner()) = sources;
    }
}

fn kind_order(k: &str) -> u8 {
    match k {
        "temperature" => 0,
        "fan" => 1,
        "load" => 2,
        "clock" => 3,
        "power" => 4,
        "voltage" => 5,
        "current" => 6,
        _ => 7,
    }
}

fn csv(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// "2026-12-16 18:40:05" in UTC, without a date library.
pub fn stamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Howard Hinnant's civil-from-days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

pub fn spawn(hub: Hub, fans: FanShared) {
    std::thread::Builder::new()
        .name("arksense-sensors".into())
        .spawn(move || run(hub, fans))
        .expect("sensor thread");
}

fn run(hub: Hub, fans: FanShared) {
    let started = Instant::now();
    let demo = DEMO.load(Ordering::Relaxed);
    let mut lhm_next = Instant::now();
    let mut lhm_cache: (Vec<Reading>, SourceStatus) =
        (Vec::new(), SourceStatus { name: "LibreHardwareMonitor".into(), ok: false, detail: "Not checked yet".into() });
    #[cfg(windows)]
    let mut nv = nvml::Nvml::load();
    #[cfg(windows)]
    let mut pdh = crate::winsensors::Pdh::open();
    #[cfg(windows)]
    let amd = crate::winsensors::adl::Adl::load();
    while !hub.stop.load(Ordering::SeqCst) {
        let mut list = Vec::new();
        let mut sources = Vec::new();
        if demo {
            list = demo_readings(started.elapsed().as_secs_f64());
            sources.push(SourceStatus { name: "Demo".into(), ok: true, detail: "Simulated readings".into() });
        } else {
            let (mut v, st) = fan_chip(&fans);
            list.append(&mut v);
            sources.push(st);
            #[cfg(windows)]
            {
                let (mut v, st) = match pdh.as_mut() {
                    Some(p) => p.read(),
                    None => (Vec::new(), SourceStatus { name: "Windows".into(), ok: false, detail: "Performance counters unavailable".into() }),
                };
                list.append(&mut v);
                sources.push(st);
                let (mut v, st) = match &amd {
                    Ok(a) => a.read(),
                    Err(e) => (Vec::new(), SourceStatus { name: "AMD".into(), ok: false, detail: e.clone() }),
                };
                list.append(&mut v);
                sources.push(st);
                let (mut v, st) = match nv.as_mut() {
                    Some(n) => n.read(),
                    None => (Vec::new(), SourceStatus { name: "NVIDIA".into(), ok: false, detail: "No NVIDIA driver found".into() }),
                };
                list.append(&mut v);
                sources.push(st);
            }
            // LibreHardwareMonitor: once a second while it answers, every 10 s while it doesn't.
            if Instant::now() >= lhm_next {
                lhm_cache = lhm::read("127.0.0.1:8085");
                lhm_next = Instant::now() + if lhm_cache.1.ok { Duration::from_millis(900) } else { Duration::from_secs(10) };
            }
            list.extend(lhm_cache.0.iter().cloned());
            sources.push(lhm_cache.1.clone());
            let (mut v, st) = hwinfo::read();
            list.append(&mut v);
            sources.push(st);
        }
        hub.publish(list, sources);
        hub.write_log(started);
        std::thread::sleep(Duration::from_millis(1000));
    }
    hub.stop_log();
}

fn fan_chip(fans: &FanShared) -> (Vec<Reading>, SourceStatus) {
    let v = fans.view.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let device = if v.chip.is_empty() { "Fan chip".to_string() } else { v.chip.clone() };
    let mut out = Vec::new();
    for (n, t) in &v.temps {
        out.push(Reading {
            id: format!("fanchip/temp/{n}"),
            source: "Fan chip".into(),
            device: device.clone(),
            label: match n.as_str() {
                "cpu_package" => "CPU package".into(),
                "CPUTIN" => "CPU socket".into(),
                "SYSTIN" => "Motherboard".into(),
                o => o.to_string(),
            },
            kind: "temperature".into(),
            value: *t as f64,
            unit: "°C".into(),
        });
    }
    for c in &v.channels {
        out.push(Reading {
            id: format!("fanchip/fan/{}", c.index),
            source: "Fan chip".into(),
            device: device.clone(),
            label: c.name.trim_end_matches('?').to_string(),
            kind: "fan".into(),
            value: c.rpm.unwrap_or(0) as f64,
            unit: "RPM".into(),
        });
    }
    for x in &v.extra {
        let dev = if x.key.starts_with("cpu/") { "CPU".to_string() } else { device.clone() };
        out.push(Reading {
            id: format!("fanchip/{}", x.key),
            source: "Fan chip".into(),
            device: dev,
            label: x.label.clone(),
            kind: x.kind.into(),
            value: x.value as f64,
            unit: x.unit.into(),
        });
    }
    let ok = !out.is_empty();
    let detail = if ok { format!("{} readings", out.len()) } else { "No readings: needs admin rights and the PawnIO driver (Settings, Setup)".into() };
    (out, SourceStatus { name: "Fan chip".into(), ok, detail })
}

fn demo_readings(t: f64) -> Vec<Reading> {
    let w = |a: f64, b: f64, p: f64| a + b * (t * p).sin();
    let r = |src: &str, dev: &str, label: &str, kind: &str, value: f64, unit: &str| Reading {
        id: format!("demo/{dev}/{kind}/{label}"),
        source: src.into(),
        device: dev.into(),
        label: label.into(),
        kind: kind.into(),
        value: (value * 10.0).round() / 10.0,
        unit: unit.into(),
    };
    let cpu = "Intel Core i9-10900K";
    let gpu = "NVIDIA GeForce RTX 3080";
    let board = "ASUS ROG STRIX Z490-E";
    let mut v = vec![
        r("LibreHardwareMonitor", cpu, "CPU Package", "temperature", w(58.0, 12.0, 0.15), "°C"),
        r("LibreHardwareMonitor", cpu, "Core Max", "temperature", w(62.0, 14.0, 0.17), "°C"),
        r("LibreHardwareMonitor", cpu, "CPU Total", "load", w(24.0, 18.0, 0.3).max(1.0), "%"),
        r("LibreHardwareMonitor", cpu, "CPU Package", "power", w(78.0, 40.0, 0.2), "W"),
        r("LibreHardwareMonitor", cpu, "CPU Core #1", "clock", w(4800.0, 300.0, 0.4), "MHz"),
        r("LibreHardwareMonitor", cpu, "CPU Core", "voltage", w(1.24, 0.06, 0.4), "V"),
        r("NVIDIA", gpu, "GPU Core", "temperature", w(54.0, 9.0, 0.11), "°C"),
        r("NVIDIA", gpu, "GPU Core", "load", w(35.0, 30.0, 0.25).max(0.0), "%"),
        r("NVIDIA", gpu, "GPU Power", "power", w(140.0, 90.0, 0.2), "W"),
        r("NVIDIA", gpu, "GPU Core", "clock", w(1700.0, 200.0, 0.3), "MHz"),
        r("NVIDIA", gpu, "GPU Fan", "fan", w(45.0, 10.0, 0.1), "%"),
        r("LibreHardwareMonitor", board, "Motherboard", "temperature", w(34.0, 2.0, 0.05), "°C"),
        r("LibreHardwareMonitor", board, "VRM", "temperature", w(48.0, 6.0, 0.08), "°C"),
        r("LibreHardwareMonitor", board, "+12V", "voltage", w(12.1, 0.03, 0.5), "V"),
        r("LibreHardwareMonitor", board, "+5V", "voltage", w(5.04, 0.02, 0.5), "V"),
        r("LibreHardwareMonitor", board, "CHA_FAN1", "fan", w(1150.0, 120.0, 0.12), "RPM"),
        r("LibreHardwareMonitor", board, "CHA_FAN2", "fan", w(980.0, 60.0, 0.12), "RPM"),
        r("LibreHardwareMonitor", board, "AIO_PUMP", "fan", 2600.0, "RPM"),
        r("LibreHardwareMonitor", "Samsung SSD 980 PRO", "Composite", "temperature", w(41.0, 3.0, 0.05), "°C"),
        r("LibreHardwareMonitor", "Generic Memory", "Memory", "load", w(46.0, 4.0, 0.03), "%"),
    ];
    v.push(r("LibreHardwareMonitor", board, "CPU_FAN", "fan", 0.0, "RPM"));
    v
}

// ---------------------------------------------------------------- LibreHardwareMonitor

/// LibreHardwareMonitor's "Remote Web Server" (Options menu, default port 8085)
/// serves its whole sensor tree as data.json. LibreHardwareMonitor is MPL-2.0;
/// we only read that JSON.
pub mod lhm {
    use super::{Reading, SourceStatus};
    use serde_json::Value;

    pub fn read(host: &str) -> (Vec<Reading>, SourceStatus) {
        let name = "LibreHardwareMonitor".to_string();
        match arklight_devices::wled::http(host, "GET", "/data.json", None) {
            Ok(body) => match serde_json::from_str::<Value>(&body) {
                Ok(v) => {
                    let list = parse(&v);
                    let detail = format!("{} readings from its web server", list.len());
                    (list, SourceStatus { name, ok: true, detail })
                }
                Err(e) => (Vec::new(), SourceStatus { name, ok: false, detail: format!("Unreadable answer: {e}") }),
            },
            Err(_) => (
                Vec::new(),
                SourceStatus {
                    name,
                    ok: false,
                    detail: "Not running. Open it, then Options > Remote Web Server > Run (port 8085).".into(),
                },
            ),
        }
    }

    fn kind_of(group: &str) -> &'static str {
        match group.to_ascii_lowercase().as_str() {
            "temperatures" => "temperature",
            "voltages" => "voltage",
            "fans" => "fan",
            "currents" => "current",
            "powers" => "power",
            "clocks" => "clock",
            "load" | "levels" => "load",
            "controls" => "load",
            "data" | "smalldata" | "throughput" => "data",
            _ => "other",
        }
    }

    /// "1,234.5 RPM" / "45,0 °C" -> (1234.5, "RPM")
    pub fn split_value(s: &str) -> Option<(f64, String)> {
        let s = s.trim();
        let end = s.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',' || c == '-')).unwrap_or(s.len());
        let (num, unit) = s.split_at(end);
        if num.is_empty() {
            return None;
        }
        // One comma and no dot is a decimal comma; otherwise commas group thousands.
        let num = if num.contains(',') && !num.contains('.') && num.matches(',').count() == 1 {
            num.replace(',', ".")
        } else {
            num.replace(',', "")
        };
        Some((num.parse().ok()?, unit.trim().to_string()))
    }

    pub fn parse(root: &Value) -> Vec<Reading> {
        let mut out = Vec::new();
        walk(root, &mut Vec::new(), &mut out);
        out
    }

    fn walk(node: &Value, path: &mut Vec<String>, out: &mut Vec<Reading>) {
        let text = node.get("Text").and_then(Value::as_str).unwrap_or("").to_string();
        let children = node.get("Children").and_then(Value::as_array);
        match children {
            Some(ch) if !ch.is_empty() => {
                path.push(text);
                for c in ch {
                    walk(c, path, out);
                }
                path.pop();
            }
            _ => {
                // A leaf: path is [root "Sensor", computer, hardware.., group].
                if path.len() < 3 {
                    return;
                }
                let Some((value, unit)) = node.get("Value").and_then(Value::as_str).and_then(split_value) else { return };
                let group = path.last().cloned().unwrap_or_default();
                let device = path[2..path.len() - 1].join(" / ");
                let id = node
                    .get("SensorId")
                    .and_then(Value::as_str)
                    .map(|s| format!("lhm{s}"))
                    .unwrap_or_else(|| format!("lhm/{device}/{group}/{text}"));
                out.push(Reading { id, source: "LibreHardwareMonitor".into(), device, label: text, kind: kind_of(&group).into(), value, unit });
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn reads_the_sensor_tree() {
            let j: Value = serde_json::from_str(
                r#"{"id":0,"Text":"Sensor","Children":[{"id":1,"Text":"MY-PC","Children":[
                    {"id":2,"Text":"Intel Core i9-10900K","Children":[
                        {"id":3,"Text":"Temperatures","Children":[
                            {"id":4,"Text":"CPU Package","Value":"61,0 °C","SensorId":"/intelcpu/0/temperature/10"}]},
                        {"id":5,"Text":"Clocks","Children":[{"id":6,"Text":"Core #1","Value":"4,800.0 MHz"}]}]},
                    {"id":7,"Text":"ASUS ROG STRIX Z490-E","Children":[
                        {"id":8,"Text":"Nuvoton NCT6798D","Children":[
                            {"id":9,"Text":"Fans","Children":[{"id":10,"Text":"Fan #2","Value":"1152 RPM"}]}]}]}]}]}"#,
            )
            .unwrap();
            let r = parse(&j);
            assert_eq!(r.len(), 3);
            assert_eq!(r[0].id, "lhm/intelcpu/0/temperature/10");
            assert_eq!((r[0].value, r[0].unit.as_str(), r[0].kind.as_str()), (61.0, "°C", "temperature"));
            assert_eq!(r[1].value, 4800.0);
            assert_eq!(r[2].device, "ASUS ROG STRIX Z490-E / Nuvoton NCT6798D");
            assert_eq!(r[2].kind, "fan");
        }
    }
}

// ---------------------------------------------------------------- HWiNFO

/// HWiNFO publishes its sensors in shared memory when "Shared Memory Support"
/// is ticked in its settings. The free version turns that off after 12 hours;
/// tick it again or use HWiNFO Pro. Layout from HWiNFO's published shared
/// memory description (packed structs, little-endian).
#[cfg_attr(not(windows), allow(dead_code))]
pub mod hwinfo {
    use super::{Reading, SourceStatus};

    fn u32_at(b: &[u8], o: usize) -> Option<u32> {
        Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
    }
    fn f64_at(b: &[u8], o: usize) -> Option<f64> {
        Some(f64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?))
    }
    fn str_at(b: &[u8], o: usize, n: usize) -> String {
        let s = b.get(o..o + n).unwrap_or(&[]);
        let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
        String::from_utf8_lossy(&s[..end]).trim().to_string()
    }

    /// Parse a copy of the shared memory block.
    pub fn parse(b: &[u8]) -> Result<Vec<Reading>, String> {
        let sig = u32_at(b, 0).ok_or("too short")?;
        if sig != u32::from_le_bytes(*b"SiWH") {
            return Err("HWiNFO's shared memory is switched off".into());
        }
        let s_off = u32_at(b, 20).ok_or("bad header")? as usize;
        let s_size = u32_at(b, 24).ok_or("bad header")? as usize;
        let s_num = u32_at(b, 28).ok_or("bad header")? as usize;
        let r_off = u32_at(b, 32).ok_or("bad header")? as usize;
        let r_size = u32_at(b, 36).ok_or("bad header")? as usize;
        let r_num = u32_at(b, 40).ok_or("bad header")? as usize;
        let sensors: Vec<String> = (0..s_num.min(4096))
            .map(|i| {
                let o = s_off + i * s_size;
                let user = str_at(b, o + 136, 128);
                if user.is_empty() { str_at(b, o + 8, 128) } else { user }
            })
            .collect();
        let mut out = Vec::new();
        for i in 0..r_num.min(65_536) {
            let o = r_off + i * r_size;
            let (Some(kind), Some(si), Some(rid), Some(value)) = (u32_at(b, o), u32_at(b, o + 4), u32_at(b, o + 8), f64_at(b, o + 284)) else {
                break;
            };
            let user = str_at(b, o + 140, 128);
            let label = if user.is_empty() { str_at(b, o + 12, 128) } else { user };
            let device = sensors.get(si as usize).cloned().unwrap_or_default();
            let kind = match kind {
                1 => "temperature",
                2 => "voltage",
                3 => "fan",
                4 => "current",
                5 => "power",
                6 => "clock",
                7 => "load",
                0 => continue,
                _ => "other",
            };
            out.push(Reading {
                id: format!("hwinfo/{si}/{rid}"),
                source: "HWiNFO".into(),
                device,
                label,
                kind: kind.into(),
                value,
                unit: str_at(b, o + 268, 16),
            });
        }
        Ok(out)
    }

    #[cfg(windows)]
    pub fn read() -> (Vec<Reading>, SourceStatus) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Memory::{MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, VirtualQuery, FILE_MAP_READ, MEMORY_BASIC_INFORMATION};
        let name = "HWiNFO".to_string();
        let off = |d: &str| (Vec::new(), SourceStatus { name: "HWiNFO".into(), ok: false, detail: d.into() });
        let wide: Vec<u16> = "Global\\HWiNFO_SENS_SM2".encode_utf16().chain(Some(0)).collect();
        unsafe {
            let h = OpenFileMappingW(FILE_MAP_READ, 0, wide.as_ptr());
            if h.is_null() {
                return off("Not running, or Shared Memory Support is off in its settings (the free version turns it off after 12 hours).");
            }
            let view = MapViewOfFile(h, FILE_MAP_READ, 0, 0, 0);
            if view.Value.is_null() {
                CloseHandle(h);
                return off("Couldn't open its shared memory");
            }
            let mut info: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
            VirtualQuery(view.Value, &mut info, std::mem::size_of::<MEMORY_BASIC_INFORMATION>());
            let bytes = std::slice::from_raw_parts(view.Value as *const u8, info.RegionSize).to_vec();
            UnmapViewOfFile(view);
            CloseHandle(h);
            match parse(&bytes) {
                Ok(v) => {
                    let detail = format!("{} readings from shared memory", v.len());
                    (v, SourceStatus { name, ok: true, detail })
                }
                Err(e) => off(&e),
            }
        }
    }

    #[cfg(not(windows))]
    pub fn read() -> (Vec<Reading>, SourceStatus) {
        (Vec::new(), SourceStatus { name: "HWiNFO".into(), ok: false, detail: "Windows only".into() })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn reads_a_packed_block() {
            let (s_size, r_size) = (264usize, 316usize);
            let s_off = 44usize;
            let r_off = s_off + s_size;
            let mut b = vec![0u8; r_off + 2 * r_size];
            b[0..4].copy_from_slice(b"SiWH");
            for (o, v) in [(20, s_off), (24, s_size), (28, 1), (32, r_off), (36, r_size), (40, 2)] {
                b[o..o + 4].copy_from_slice(&(v as u32).to_le_bytes());
            }
            b[s_off + 8..s_off + 8 + 9].copy_from_slice(b"CPU [#0]:");
            for (i, (kind, label, unit, val)) in [(1u32, "Core Max", "°C", 63.5f64), (3, "CPU", "RPM", 1210.0)].iter().enumerate() {
                let o = r_off + i * r_size;
                b[o..o + 4].copy_from_slice(&kind.to_le_bytes());
                b[o + 8..o + 12].copy_from_slice(&(i as u32 + 7).to_le_bytes());
                b[o + 12..o + 12 + label.len()].copy_from_slice(label.as_bytes());
                b[o + 268..o + 268 + unit.len()].copy_from_slice(unit.as_bytes());
                b[o + 284..o + 292].copy_from_slice(&val.to_le_bytes());
            }
            let r = parse(&b).unwrap();
            assert_eq!(r.len(), 2);
            assert_eq!(r[0].device, "CPU [#0]:");
            assert_eq!((r[0].label.as_str(), r[0].unit.as_str(), r[0].value), ("Core Max", "°C", 63.5));
            assert_eq!(r[1].kind, "fan");
            assert_eq!(r[1].id, "hwinfo/0/8");
            b[0] = b'D';
            assert!(parse(&b).is_err());
        }
    }
}

// ---------------------------------------------------------------- NVIDIA (NVML)

/// NVML ships with every NVIDIA driver (nvml.dll). Loaded at run time, so
/// ArkSense still starts on machines without it.
#[cfg(windows)]
mod nvml {
    use super::{Reading, SourceStatus};
    use std::ffi::{c_char, c_void};

    type Dev = *mut c_void;
    pub struct Nvml {
        _lib: libloading::Library,
        count: unsafe extern "C" fn(*mut u32) -> i32,
        handle: unsafe extern "C" fn(u32, *mut Dev) -> i32,
        name: unsafe extern "C" fn(Dev, *mut c_char, u32) -> i32,
        temp: unsafe extern "C" fn(Dev, u32, *mut u32) -> i32,
        fan: unsafe extern "C" fn(Dev, *mut u32) -> i32,
        power: unsafe extern "C" fn(Dev, *mut u32) -> i32,
        clock: unsafe extern "C" fn(Dev, u32, *mut u32) -> i32,
        util: unsafe extern "C" fn(Dev, *mut [u32; 2]) -> i32,
    }

    unsafe impl Send for Nvml {}

    impl Nvml {
        pub fn load() -> Option<Nvml> {
            unsafe {
                let lib = libloading::Library::new("nvml.dll")
                    .or_else(|_| libloading::Library::new(r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll"))
                    .ok()?;
                let init: unsafe extern "C" fn() -> i32 = *lib.get(b"nvmlInit_v2\0").ok()?;
                if init() != 0 {
                    return None;
                }
                Some(Nvml {
                    count: *lib.get(b"nvmlDeviceGetCount_v2\0").ok()?,
                    handle: *lib.get(b"nvmlDeviceGetHandleByIndex_v2\0").ok()?,
                    name: *lib.get(b"nvmlDeviceGetName\0").ok()?,
                    temp: *lib.get(b"nvmlDeviceGetTemperature\0").ok()?,
                    fan: *lib.get(b"nvmlDeviceGetFanSpeed\0").ok()?,
                    power: *lib.get(b"nvmlDeviceGetPowerUsage\0").ok()?,
                    clock: *lib.get(b"nvmlDeviceGetClockInfo\0").ok()?,
                    util: *lib.get(b"nvmlDeviceGetUtilizationRates\0").ok()?,
                    _lib: lib,
                })
            }
        }

        pub fn read(&mut self) -> (Vec<Reading>, SourceStatus) {
            let mut out = Vec::new();
            unsafe {
                let mut n = 0u32;
                if (self.count)(&mut n) != 0 {
                    n = 0;
                }
                for i in 0..n {
                    let mut d: Dev = std::ptr::null_mut();
                    if (self.handle)(i, &mut d) != 0 {
                        continue;
                    }
                    let mut buf = [0 as c_char; 96];
                    let device = if (self.name)(d, buf.as_mut_ptr(), 96) == 0 {
                        std::ffi::CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned()
                    } else {
                        format!("NVIDIA GPU {i}")
                    };
                    let mut push = |key: &str, label: &str, kind: &str, value: f64, unit: &str| {
                        out.push(Reading {
                            id: format!("nvml/{i}/{key}"),
                            source: "NVIDIA".into(),
                            device: device.clone(),
                            label: label.into(),
                            kind: kind.into(),
                            value,
                            unit: unit.into(),
                        })
                    };
                    let mut v = 0u32;
                    if (self.temp)(d, 0, &mut v) == 0 {
                        push("temp", "GPU Core", "temperature", v as f64, "°C");
                    }
                    if (self.fan)(d, &mut v) == 0 {
                        push("fan", "GPU Fan", "fan", v as f64, "%");
                    }
                    if (self.power)(d, &mut v) == 0 {
                        push("power", "GPU Power", "power", v as f64 / 1000.0, "W");
                    }
                    if (self.clock)(d, 0, &mut v) == 0 {
                        push("clock", "GPU Core", "clock", v as f64, "MHz");
                    }
                    if (self.clock)(d, 2, &mut v) == 0 {
                        push("memclock", "GPU Memory", "clock", v as f64, "MHz");
                    }
                    let mut u = [0u32; 2];
                    if (self.util)(d, &mut u) == 0 {
                        push("load", "GPU Core", "load", u[0] as f64, "%");
                        push("memload", "GPU Memory controller", "load", u[1] as f64, "%");
                    }
                }
            }
            let detail = format!("{} readings", out.len());
            (out, SourceStatus { name: "NVIDIA".into(), ok: true, detail })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_stamp() {
        assert_eq!(stamp(0), "1970-01-01 00:00:00");
        assert_eq!(stamp(1_797_445_664), "2026-12-16 18:27:44");
    }

    #[test]
    fn values_with_commas() {
        assert_eq!(lhm::split_value("1,234.5 RPM"), Some((1234.5, "RPM".into())));
        assert_eq!(lhm::split_value("45,5 °C"), Some((45.5, "°C".into())));
        assert_eq!(lhm::split_value("-"), None);
    }

    #[test]
    fn log_writes_csv() {
        let hub = SensorHub::default();
        hub.publish(demo_readings(1.0), Vec::new());
        let ids: Vec<String> = hub.readings.lock().unwrap().iter().take(2).map(|r| r.id.clone()).collect();
        std::env::set_var("APPDATA", std::env::temp_dir().join("arksense-test"));
        let path = hub.start_log(ids, 1).unwrap();
        hub.write_log(Instant::now());
        let back = hub.stop_log().unwrap();
        assert_eq!(path, back);
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("time_utc,seconds,"));
        assert_eq!(lines[1].split(',').count(), 4);
    }
}
