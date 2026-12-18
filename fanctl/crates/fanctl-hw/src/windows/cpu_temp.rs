//! CPU readings from the CPU itself (Intel), through PawnIO's IntelMSR
//! module. Read-only. MSRs used:
//!
//! * 0x1A2 TEMPERATURE_TARGET (TjMax), 0x1B1 PACKAGE_THERM_STATUS,
//!   0x19C THERM_STATUS per core: temperatures as degrees below TjMax.
//! * 0xCE PLATFORM_INFO bits 15:8: the base ratio (x 100 MHz).
//! * 0xE7 MPERF / 0xE8 APERF per core: effective clock = base x dAPERF/dMPERF.
//! * 0x606 RAPL_POWER_UNIT bits 12:8 (energy unit 1/2^n J),
//!   0x611 PKG_ENERGY_STATUS, 0x639 PP0_ENERGY_STATUS: power from energy over time.
//!
//! Per-core MSRs are read with the thread pinned to one logical CPU of each
//! physical core, then the thread's affinity is put back.

use super::pawnio::PawnIo;
use anyhow::Result;
use fanctl_core::hw::ExtraReading;
use std::path::Path;
use std::time::Instant;

const MSR_TEMPERATURE_TARGET: i64 = 0x1A2;
const MSR_PACKAGE_THERM_STATUS: i64 = 0x1B1;
const MSR_THERM_STATUS: i64 = 0x19C;
const MSR_PLATFORM_INFO: i64 = 0xCE;
const MSR_MPERF: i64 = 0xE7;
const MSR_APERF: i64 = 0xE8;
const MSR_RAPL_POWER_UNIT: i64 = 0x606;
const MSR_PKG_ENERGY: i64 = 0x611;
const MSR_PP0_ENERGY: i64 = 0x639;

pub struct CpuTemp {
    pio: PawnIo,
    tj_max: f32,
    base_mhz: f32,
    energy_unit: f64,
    /// One affinity mask per physical core.
    cores: Vec<usize>,
    last_perf: Vec<Option<(u64, u64)>>,
    last_energy: Option<(Instant, u32, u32)>,
}

impl CpuTemp {
    pub fn open(module: &Path) -> Result<Self> {
        let pio = PawnIo::load(module)?;
        let target = pio.execute("ioctl_read_msr", &[MSR_TEMPERATURE_TARGET], 1)?[0] as u64;
        let tj = ((target >> 16) & 0xFF) as f32;
        // i9-10900K TjMax is 100 °C. Fall back to that if the MSR looks odd.
        let tj_max = if (80.0..=115.0).contains(&tj) { tj } else { 100.0 };
        let base_mhz = pio
            .execute("ioctl_read_msr", &[MSR_PLATFORM_INFO], 1)
            .map(|v| (((v[0] as u64) >> 8) & 0xFF) as f32 * 100.0)
            .unwrap_or(0.0);
        let energy_unit = pio
            .execute("ioctl_read_msr", &[MSR_RAPL_POWER_UNIT], 1)
            .map(|v| 1.0 / (1u64 << (((v[0] as u64) >> 8) & 0x1F)) as f64)
            .unwrap_or(0.0);
        let cores = physical_core_masks();
        let n = cores.len();
        Ok(CpuTemp { pio, tj_max, base_mhz, energy_unit, cores, last_perf: vec![None; n], last_energy: None })
    }

    pub fn read(&self) -> Result<f32> {
        let v = self.pio.execute("ioctl_read_msr", &[MSR_PACKAGE_THERM_STATUS], 1)?[0] as u64;
        let below = ((v >> 16) & 0x7F) as f32;
        Ok(self.tj_max - below)
    }

    fn msr(&self, reg: i64) -> Option<u64> {
        self.pio.execute("ioctl_read_msr", &[reg], 1).ok().map(|v| v[0] as u64)
    }

    /// Core temperatures, effective clocks and package/core power.
    pub fn read_extra(&mut self, out: &mut Vec<ExtraReading>) {
        for i in 0..self.cores.len() {
            let mask = self.cores[i];
            let Some(_pin) = Pin::to(mask) else { continue };
            if let Some(v) = self.msr(MSR_THERM_STATUS) {
                // Bit 31: the reading is valid.
                if v & (1 << 31) != 0 {
                    let t = self.tj_max - ((v >> 16) & 0x7F) as f32;
                    out.push(ExtraReading { key: format!("cpu/core{}/temp", i + 1), label: format!("CPU core #{}", i + 1), kind: "temperature", value: t, unit: "°C" });
                }
            }
            if self.base_mhz > 0.0 {
                if let (Some(m), Some(a)) = (self.msr(MSR_MPERF), self.msr(MSR_APERF)) {
                    if let Some((m0, a0)) = self.last_perf[i] {
                        let dm = m.wrapping_sub(m0);
                        let da = a.wrapping_sub(a0);
                        if dm > 0 {
                            let mhz = self.base_mhz * da as f32 / dm as f32;
                            if (100.0..10_000.0).contains(&mhz) {
                                out.push(ExtraReading { key: format!("cpu/core{}/clock", i + 1), label: format!("CPU core #{}", i + 1), kind: "clock", value: mhz, unit: "MHz" });
                            }
                        }
                    }
                    self.last_perf[i] = Some((m, a));
                }
            }
        }
        if self.energy_unit > 0.0 {
            if let (Some(pkg), Some(pp0)) = (self.msr(MSR_PKG_ENERGY), self.msr(MSR_PP0_ENERGY)) {
                let (pkg, pp0) = (pkg as u32, pp0 as u32);
                let now = Instant::now();
                if let Some((t0, p0, c0)) = self.last_energy {
                    let dt = now.duration_since(t0).as_secs_f64();
                    if dt > 0.05 {
                        let w_pkg = pkg.wrapping_sub(p0) as f64 * self.energy_unit / dt;
                        let w_core = pp0.wrapping_sub(c0) as f64 * self.energy_unit / dt;
                        if w_pkg < 1000.0 {
                            out.push(ExtraReading { key: "cpu/power/package".into(), label: "CPU package".into(), kind: "power", value: w_pkg as f32, unit: "W" });
                        }
                        if w_core < 1000.0 {
                            out.push(ExtraReading { key: "cpu/power/cores".into(), label: "CPU cores".into(), kind: "power", value: w_core as f32, unit: "W" });
                        }
                    }
                }
                self.last_energy = Some((now, pkg, pp0));
            }
        }
    }
}

/// Pins the current thread to `mask` until dropped.
struct Pin(usize);

impl Pin {
    fn to(mask: usize) -> Option<Pin> {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
        let old = unsafe { SetThreadAffinityMask(GetCurrentThread(), mask) };
        if old == 0 {
            return None;
        }
        // Let the scheduler move us before the MSR read.
        std::thread::yield_now();
        Some(Pin(old))
    }
}

impl Drop for Pin {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
        unsafe { SetThreadAffinityMask(GetCurrentThread(), self.0) };
    }
}

/// One mask with a single logical CPU per physical core, in core order.
fn physical_core_masks() -> Vec<usize> {
    use windows_sys::Win32::System::SystemInformation::{GetLogicalProcessorInformation, RelationProcessorCore, SYSTEM_LOGICAL_PROCESSOR_INFORMATION};
    let mut len: u32 = 0;
    unsafe { GetLogicalProcessorInformation(std::ptr::null_mut(), &mut len) };
    let size = std::mem::size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>();
    if len == 0 || size == 0 {
        return Vec::new();
    }
    let mut buf: Vec<SYSTEM_LOGICAL_PROCESSOR_INFORMATION> = Vec::with_capacity(len as usize / size + 1);
    let ok = unsafe { GetLogicalProcessorInformation(buf.as_mut_ptr(), &mut len) };
    if ok == 0 {
        return Vec::new();
    }
    unsafe { buf.set_len(len as usize / size) };
    let mut out: Vec<usize> = buf
        .iter()
        .filter(|i| i.Relationship == RelationProcessorCore && i.ProcessorMask != 0)
        .map(|i| {
            let m = i.ProcessorMask;
            m & m.wrapping_neg() // lowest logical CPU of the core
        })
        .collect();
    out.sort_unstable();
    out
}
