//! Readings Windows gives without any driver or admin rights, through its
//! performance counters: CPU load per thread and in total, the CPU's
//! effective clock, GPU load per engine type, and memory use. Plus AMD
//! Radeon/FirePro temperature, fan and clocks through AMD's own display
//! library (atiadlxx.dll), when the AMD driver is installed.

#![cfg(windows)]

use crate::sensors::{Reading, SourceStatus};
use windows_sys::Win32::System::Performance::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn reading(id: String, device: &str, label: String, kind: &str, value: f64, unit: &str) -> Reading {
    Reading { id, source: "Windows".into(), device: device.into(), label, kind: kind.into(), value, unit: unit.into() }
}

pub struct Pdh {
    query: isize,
    cpu: isize,
    perf: isize,
    freq: isize,
    gpu: isize,
    primed: bool,
}

impl Pdh {
    pub fn open() -> Option<Pdh> {
        let mut q: isize = 0;
        if unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut q) } != 0 {
            return None;
        }
        let add = |path: &str| -> isize {
            let mut c: isize = 0;
            let w = wide(path);
            if unsafe { PdhAddEnglishCounterW(q, w.as_ptr(), 0, &mut c) } != 0 {
                0
            } else {
                c
            }
        };
        let cpu = add(r"\Processor(*)\% Processor Time");
        let perf = add(r"\Processor Information(_Total)\% Processor Performance");
        let freq = add(r"\Processor Information(_Total)\Processor Frequency");
        let gpu = add(r"\GPU Engine(*)\Utilization Percentage");
        unsafe { PdhCollectQueryData(q) };
        Some(Pdh { query: q, cpu, perf, freq, gpu, primed: false })
    }

    fn array(counter: isize) -> Vec<(String, f64)> {
        if counter == 0 {
            return Vec::new();
        }
        let mut size: u32 = 0;
        let mut count: u32 = 0;
        let r = unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, std::ptr::null_mut()) };
        if r != PDH_MORE_DATA || size == 0 {
            return Vec::new();
        }
        // The buffer holds the items followed by their name strings.
        let mut buf = vec![0u64; size as usize / 8 + 1];
        let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        let r = unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, items) };
        if r != 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        for i in 0..count as usize {
            let it = unsafe { &*items.add(i) };
            if it.FmtValue.CStatus != 0 {
                continue;
            }
            let name = unsafe {
                let p = it.szName;
                let mut n = 0;
                while *p.add(n) != 0 {
                    n += 1;
                }
                String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
            };
            out.push((name, unsafe { it.FmtValue.Anonymous.doubleValue }));
        }
        out
    }

    pub fn read(&mut self) -> (Vec<Reading>, SourceStatus) {
        let mut out = Vec::new();
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return (out, SourceStatus { name: "Windows".into(), ok: false, detail: "Performance counters unavailable".into() });
        }
        if !self.primed {
            // Rates need two samples; the first read only primes them.
            self.primed = true;
        }
        let mut cpus = Self::array(self.cpu);
        cpus.sort_by_key(|(n, _)| n.parse::<u32>().unwrap_or(u32::MAX));
        for (name, v) in cpus {
            if name == "_Total" {
                out.push(reading("win/cpu/load".into(), "CPU", "CPU total".into(), "load", v.clamp(0.0, 100.0), "%"));
            } else if let Ok(n) = name.parse::<u32>() {
                out.push(reading(format!("win/cpu/load/{n}"), "CPU", format!("CPU thread #{}", n + 1), "load", v.clamp(0.0, 100.0), "%"));
            }
        }
        let base = Self::array(self.freq).first().map(|x| x.1).unwrap_or(0.0);
        let perf = Self::array(self.perf).first().map(|x| x.1).unwrap_or(0.0);
        if base > 0.0 && perf > 0.0 {
            out.push(reading("win/cpu/clock".into(), "CPU", "CPU effective clock".into(), "clock", base * perf / 100.0, "MHz"));
        }
        // GPU engines: instance names look like "pid_1234_luid_0x..._phys_0_eng_0_engtype_3D".
        // Sum each engine type per adapter, as Task Manager does.
        let mut per: std::collections::BTreeMap<(String, String), f64> = Default::default();
        for (name, v) in Self::array(self.gpu) {
            let luid = name.split("_luid_").nth(1).and_then(|s| s.split("_phys").next()).unwrap_or("").to_string();
            let ty = name.rsplit("engtype_").next().unwrap_or("").to_string();
            if ty.is_empty() {
                continue;
            }
            *per.entry((luid, ty)).or_default() += v;
        }
        let adapters: Vec<String> = {
            let mut a: Vec<String> = per.keys().map(|k| k.0.clone()).collect();
            a.dedup();
            a
        };
        for ((luid, ty), v) in &per {
            if !matches!(ty.as_str(), "3D" | "Compute_0" | "VideoDecode" | "VideoEncode" | "Copy") {
                continue;
            }
            let gpu_n = adapters.iter().position(|a| a == luid).unwrap_or(0) + 1;
            let dev = if adapters.len() > 1 { format!("GPU {gpu_n}") } else { "GPU".to_string() };
            out.push(reading(format!("win/gpu/{luid}/{ty}"), &dev, format!("GPU {}", ty.replace('_', " ")), "load", v.clamp(0.0, 100.0), "%"));
        }
        let mut m: windows_sys::Win32::System::SystemInformation::MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        m.dwLength = std::mem::size_of_val(&m) as u32;
        if unsafe { windows_sys::Win32::System::SystemInformation::GlobalMemoryStatusEx(&mut m) } != 0 {
            let gb = |b: u64| b as f64 / (1u64 << 30) as f64;
            out.push(reading("win/mem/load".into(), "Memory", "Memory used".into(), "load", m.dwMemoryLoad as f64, "%"));
            out.push(reading("win/mem/used".into(), "Memory", "Memory used".into(), "data", gb(m.ullTotalPhys - m.ullAvailPhys), "GB"));
            out.push(reading("win/mem/free".into(), "Memory", "Memory available".into(), "data", gb(m.ullAvailPhys), "GB"));
        }
        let n = out.len();
        (out, SourceStatus { name: "Windows".into(), ok: n > 0, detail: format!("{n} readings, no driver needed") })
    }
}

// ---------------------------------------------------------------------------
// AMD display library (ADL). Overdrive 5 calls, which Radeon and FirePro
// drivers have long provided. Best effort: newer cards may answer only to
// newer calls, and then this source just says so.

pub mod adl {
    use super::*;
    use libloading::{Library, Symbol};
    use std::os::raw::{c_char, c_int, c_void};

    type Malloc = unsafe extern "system" fn(c_int) -> *mut c_void;
    type Create = unsafe extern "C" fn(Malloc, c_int) -> c_int;
    type NumAdapters = unsafe extern "C" fn(*mut c_int) -> c_int;
    type AdapterInfoGet = unsafe extern "C" fn(*mut AdapterInfo, c_int) -> c_int;
    type ActiveGet = unsafe extern "C" fn(c_int, *mut c_int) -> c_int;
    type TempGet = unsafe extern "C" fn(c_int, c_int, *mut Temperature) -> c_int;
    type FanGet = unsafe extern "C" fn(c_int, c_int, *mut FanSpeedValue) -> c_int;
    type ActivityGet = unsafe extern "C" fn(c_int, *mut PmActivity) -> c_int;

    #[repr(C)]
    pub struct AdapterInfo {
        size: c_int,
        adapter_index: c_int,
        udid: [c_char; 256],
        bus: c_int,
        device: c_int,
        function: c_int,
        vendor_id: c_int,
        adapter_name: [c_char; 256],
        display_name: [c_char; 256],
        present: c_int,
        exist: c_int,
        driver_path: [c_char; 256],
        driver_path_ext: [c_char; 256],
        pnp: [c_char; 256],
        os_display_index: c_int,
    }
    #[repr(C)]
    #[derive(Default)]
    pub struct Temperature {
        size: c_int,
        temperature: c_int,
    }
    #[repr(C)]
    #[derive(Default)]
    pub struct FanSpeedValue {
        size: c_int,
        speed_type: c_int,
        speed: c_int,
        flags: c_int,
    }
    #[repr(C)]
    #[derive(Default)]
    pub struct PmActivity {
        size: c_int,
        engine_clock: c_int,
        memory_clock: c_int,
        vddc: c_int,
        activity: c_int,
        level: c_int,
        bus_speed: c_int,
        bus_lanes: c_int,
        max_bus_lanes: c_int,
        reserved: c_int,
    }

    unsafe extern "system" fn malloc_cb(n: c_int) -> *mut c_void {
        // ADL keeps what it allocates for the life of the process.
        let v = vec![0u8; n.max(0) as usize].into_boxed_slice();
        Box::leak(v).as_mut_ptr().cast()
    }

    pub struct Adl {
        lib: Library,
        adapters: Vec<(c_int, String)>,
    }

    fn cstr(b: &[c_char]) -> String {
        let bytes: Vec<u8> = b.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
        String::from_utf8_lossy(&bytes).trim().to_string()
    }

    impl Adl {
        pub fn load() -> Result<Adl, String> {
            let lib = unsafe { Library::new("atiadlxx.dll") }.map_err(|_| "No AMD graphics driver found".to_string())?;
            unsafe {
                let create: Symbol<Create> = lib.get(b"ADL_Main_Control_Create\0").map_err(|e| e.to_string())?;
                if create(malloc_cb, 1) != 0 {
                    return Err("AMD's library didn't start".into());
                }
                let num: Symbol<NumAdapters> = lib.get(b"ADL_Adapter_NumberOfAdapters_Get\0").map_err(|e| e.to_string())?;
                let mut n: c_int = 0;
                if num(&mut n) != 0 || n <= 0 {
                    return Err("AMD's library lists no adapters".into());
                }
                let info_get: Symbol<AdapterInfoGet> = lib.get(b"ADL_Adapter_AdapterInfo_Get\0").map_err(|e| e.to_string())?;
                let mut infos: Vec<AdapterInfo> = (0..n).map(|_| std::mem::zeroed()).collect();
                for i in infos.iter_mut() {
                    i.size = std::mem::size_of::<AdapterInfo>() as c_int;
                }
                if info_get(infos.as_mut_ptr(), (std::mem::size_of::<AdapterInfo>() * n as usize) as c_int) != 0 {
                    return Err("AMD's library didn't describe its adapters".into());
                }
                let active: Option<Symbol<ActiveGet>> = lib.get(b"ADL_Adapter_Active_Get\0").ok();
                // One entry per physical card: the same bus number repeats per output.
                let mut seen = Vec::new();
                let mut adapters = Vec::new();
                for a in &infos {
                    if a.vendor_id != 1002 || seen.contains(&a.bus) {
                        continue;
                    }
                    if let Some(act) = &active {
                        let mut on: c_int = 0;
                        if act(a.adapter_index, &mut on) != 0 || on == 0 {
                            continue;
                        }
                    }
                    seen.push(a.bus);
                    adapters.push((a.adapter_index, cstr(&a.adapter_name)));
                }
                if adapters.is_empty() {
                    return Err("No active AMD graphics card".into());
                }
                Ok(Adl { lib, adapters })
            }
        }

        pub fn read(&self) -> (Vec<Reading>, SourceStatus) {
            let mut out = Vec::new();
            unsafe {
                let temp: Option<Symbol<TempGet>> = self.lib.get(b"ADL_Overdrive5_Temperature_Get\0").ok();
                let fan: Option<Symbol<FanGet>> = self.lib.get(b"ADL_Overdrive5_FanSpeed_Get\0").ok();
                let act: Option<Symbol<ActivityGet>> = self.lib.get(b"ADL_Overdrive5_CurrentActivity_Get\0").ok();
                for (n, (idx, name)) in self.adapters.iter().enumerate() {
                    let dev = if name.is_empty() { format!("AMD GPU {}", n + 1) } else { name.clone() };
                    let r = |key: &str, label: &str, kind: &str, v: f64, unit: &str| Reading {
                        id: format!("amd/{n}/{key}"),
                        source: "AMD".into(),
                        device: dev.clone(),
                        label: label.into(),
                        kind: kind.into(),
                        value: v,
                        unit: unit.into(),
                    };
                    if let Some(f) = &temp {
                        let mut t = Temperature { size: std::mem::size_of::<Temperature>() as c_int, ..Default::default() };
                        if f(*idx, 0, &mut t) == 0 && t.temperature > 0 {
                            out.push(r("temp", "GPU core", "temperature", t.temperature as f64 / 1000.0, "°C"));
                        }
                    }
                    if let Some(f) = &fan {
                        let mut s = FanSpeedValue { size: std::mem::size_of::<FanSpeedValue>() as c_int, speed_type: 2, ..Default::default() };
                        if f(*idx, 0, &mut s) == 0 && s.speed > 0 {
                            out.push(r("fan", "GPU fan", "fan", s.speed as f64, "RPM"));
                        }
                    }
                    if let Some(f) = &act {
                        let mut a = PmActivity { size: std::mem::size_of::<PmActivity>() as c_int, ..Default::default() };
                        if f(*idx, &mut a) == 0 {
                            // Clocks come in 10 kHz units, voltage in mV.
                            out.push(r("clock/core", "GPU core", "clock", a.engine_clock as f64 / 100.0, "MHz"));
                            out.push(r("clock/mem", "GPU memory", "clock", a.memory_clock as f64 / 100.0, "MHz"));
                            out.push(r("load", "GPU core", "load", a.activity.clamp(0, 100) as f64, "%"));
                            if a.vddc > 0 {
                                out.push(r("vddc", "GPU core", "voltage", a.vddc as f64 / 1000.0, "V"));
                            }
                        }
                    }
                }
            }
            let ok = !out.is_empty();
            let detail = if ok { format!("{} readings", out.len()) } else { "The AMD driver answered but gave no readings for this card".into() };
            (out, SourceStatus { name: "AMD".into(), ok, detail })
        }
    }
}
