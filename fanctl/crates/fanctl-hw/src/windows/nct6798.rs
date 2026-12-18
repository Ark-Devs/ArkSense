//! NCT6797D/NCT6798D/NCT6799D hardware monitor: temperatures, fan speeds and
//! the 7 PWM channels.
//!
//! Register addresses (bank << 8 | index), from the public Linux `nct6775`
//! driver and LibreHardwareMonitor:
//!
//! | what                        | channel 1..7                                        |
//! |-----------------------------|-----------------------------------------------------|
//! | fan mode (bits 7:4, 0=manual)| 0x102 0x202 0x302 0x802 0x902 0xA02 0xB02          |
//! | PWM command (manual duty)   | 0x109 0x209 0x309 0x809 0x909 0xA09 0xB09           |
//! | PWM output (read-back)      | 0x001 0x003 0x011 0x013 0x015 0xA09 0xB09           |
//! | fan RPM (16-bit, hi/lo)     | 0x4C0 0x4C2 0x4C4 0x4C6 0x4C8 0x4CA 0x4CE           |
//!
//! We never touch the DC/PWM output mode bits, the Smart Fan IV curve points, or
//! anything else the BIOS set. Manual mode is entered by clearing bits 7:4 of the
//! fan-mode register (exactly what Linux does for pwmN_enable=1), and left by
//! writing the original register values back.

use super::cpu_temp::CpuTemp;
use super::isa_mutex::IsaMutex;
use super::pawnio::PawnIo;
use super::superio::{Chip, LpcIo};
use crate::OpenOptions;
use anyhow::{bail, Context, Result};
use fanctl_core::hw::{ChannelReading, FanHardware, Snapshot};
use fanctl_core::state::{SavedChannel, SavedState};
use std::collections::BTreeMap;

const CHANNELS: usize = 7;
const REG_FAN_MODE: [u16; CHANNELS] = [0x102, 0x202, 0x302, 0x802, 0x902, 0xA02, 0xB02];
const REG_PWM_CMD: [u16; CHANNELS] = [0x109, 0x209, 0x309, 0x809, 0x909, 0xA09, 0xB09];
const REG_PWM_OUT: [u16; CHANNELS] = [0x001, 0x003, 0x011, 0x013, 0x015, 0xA09, 0xB09];
const REG_RPM: [u16; CHANNELS] = [0x4C0, 0x4C2, 0x4C4, 0x4C6, 0x4C8, 0x4CA, 0x4CE];

const REG_BANK: u8 = 0x4E;
const REG_VENDOR_HI: u16 = 0x804F; // bank bit 7 (HBACS) set → high byte
const REG_VENDOR_LO: u16 = 0x004F;
const NUVOTON_VENDOR: u16 = 0x5CA3;

/// Direct 8-bit temperature readouts (°C, signed).
/// Voltage inputs 0x480..0x48E, 8 mV per step. Names and divider factors
/// are the ROG Maximus XII Formula's (same NCT6798D, same Z490 ROG design) as
/// listed in LibreHardwareMonitor's board table; the Extreme isn't listed
/// there, so treat the names as likely, not certain. Factor = 1 + Ri/Rf.
const VOLTAGES: &[(u16, &str, &str, f32)] = &[
    (0x480, "vcore", "CPU core (Vcore)", 1.0),
    (0x481, "5v", "+5V", 5.0),
    (0x482, "avsb", "AVSB", 2.0),
    (0x483, "3vcc", "+3.3V", 2.0),
    (0x484, "12v", "+12V", 12.0),
    (0x485, "vin5", "Voltage #6", 1.0),
    (0x486, "vin6", "Voltage #7", 1.0),
    (0x487, "3vsb", "3VSB", 2.0),
    (0x488, "vbat", "CMOS battery", 2.0),
    (0x489, "vtt", "VTT", 2.0),
    (0x48A, "vin10", "Voltage #11", 1.0),
    (0x48B, "vin11", "Voltage #12", 2.0),
    (0x48C, "pch", "PCH", 1.0),
    (0x48D, "vin13", "Voltage #14", 1.0),
    (0x48E, "vin14", "Voltage #15", 1.0),
];

const DIRECT_TEMPS: &[(&str, u16)] = &[
    ("SYSTIN", 0x490),
    ("CPUTIN", 0x491),
    ("AUXTIN0", 0x492),
    ("AUXTIN1", 0x493),
    ("AUXTIN2", 0x494),
    ("AUXTIN3", 0x495),
    ("AUXTIN4", 0x496),
    ("PCH_CHIP_CPU_MAX_TEMP", 0x400),
    ("PCH_CHIP_TEMP", 0x401),
    ("PCH_CPU_TEMP", 0x402),
];

/// Monitored temperature slots whose source the BIOS picks: (value reg, source reg).
const SOURCED_TEMPS: &[(u16, u16)] = &[
    (0x027, 0x621),
    (0x150, 0x622),
    (0x670, 0xC26),
    (0x672, 0xC27),
    (0x674, 0xC28),
    (0x676, 0xC29),
    (0x678, 0xC2A),
    (0x67A, 0xC2B),
];

/// Source names for NCT6798D (index = source number), from the Linux driver.
const SOURCE_LABELS: [&str; 32] = [
    "",
    "SYSTIN",
    "CPUTIN",
    "AUXTIN0",
    "AUXTIN1",
    "AUXTIN2",
    "AUXTIN3",
    "AUXTIN4",
    "SMBUSMASTER 0",
    "SMBUSMASTER 1",
    "Virtual_TEMP",
    "Virtual_TEMP",
    "",
    "",
    "",
    "",
    "PECI Agent 0",
    "PECI Agent 1",
    "PCH_CHIP_CPU_MAX_TEMP",
    "PCH_CHIP_TEMP",
    "PCH_CPU_TEMP",
    "PCH_MCH_TEMP",
    "Agent0 Dimm0",
    "Agent0 Dimm1",
    "Agent1 Dimm0",
    "Agent1 Dimm1",
    "BYTE_TEMP0",
    "BYTE_TEMP1",
    "PECI Agent 0 Calibration",
    "PECI Agent 1 Calibration",
    "",
    "Virtual_TEMP",
];

/// Readings outside this range are treated as "no sensor connected".
fn plausible(t: f32) -> bool {
    (1.0..=115.0).contains(&t)
}

pub struct Nct679x {
    lpc: LpcIo,
    isa: IsaMutex,
    cpu: Option<CpuTemp>,
    chip: Chip,
    base: u16,
    writes_allowed: bool,
    saved: BTreeMap<usize, SavedChannel>,
    pub notes: Vec<String>,
}

impl Nct679x {
    pub fn open(opts: &OpenOptions) -> Result<Self> {
        let lpc_path = crate::find_module("LpcIO.bin", opts.module_dir.as_ref()).context(
            "LpcIO.bin not found. Download the signed modules from the official PawnIO.Modules release \
             (https://github.com/namazso/PawnIO.Modules/releases) and put LpcIO.bin and IntelMSR.bin \
             in a 'modules' folder next to fanctl.exe.",
        )?;
        let pio = PawnIo::load(&lpc_path)?;
        let mut lpc = LpcIo::new(pio);
        let isa = IsaMutex::open()?;
        let found = {
            let _g = isa.lock(2000)?;
            lpc.detect()?
        };
        let mut notes = Vec::new();
        if !found.chip.layout_known() {
            bail!(
                "{} found. Its fan registers differ from the NCT6798D, so this app won't drive it.",
                found.chip.name()
            );
        }
        let writes_allowed = found.chip.is_target() || opts.allow_untested_chip;
        if !writes_allowed {
            notes.push(format!(
                "{} is not the NCT6798D this was written for: monitor only.",
                found.chip.name()
            ));
        }
        let cpu = match crate::find_module("IntelMSR.bin", opts.module_dir.as_ref()) {
            Some(p) => match CpuTemp::open(&p) {
                Ok(c) => Some(c),
                Err(e) => {
                    notes.push(format!("CPU package temperature unavailable: {e:#}"));
                    None
                }
            },
            None => {
                notes.push(
                    "IntelMSR.bin not found: no 'cpu_package' sensor (board sensors still work)."
                        .into(),
                );
                None
            }
        };
        let me = Nct679x {
            lpc,
            isa,
            cpu,
            chip: found.chip,
            base: found.hwm_base,
            writes_allowed,
            saved: BTreeMap::new(),
            notes,
        };
        let vendor = {
            let _g = me.isa.lock(2000)?;
            ((me.rd(REG_VENDOR_HI)? as u16) << 8) | me.rd(REG_VENDOR_LO)? as u16
        };
        if vendor != NUVOTON_VENDOR {
            bail!("hardware monitor at 0x{:X} did not return the Nuvoton vendor ID (got 0x{vendor:04X}); stopping to be safe", me.base);
        }
        let _ = found.revision;
        Ok(me)
    }

    // --- raw register access. Caller holds the ISA mutex. ---

    fn select(&self, reg: u16) -> Result<()> {
        self.lpc.outb(self.base + 5, REG_BANK)?;
        self.lpc.outb(self.base + 6, (reg >> 8) as u8)?;
        self.lpc.outb(self.base + 5, (reg & 0xFF) as u8)
    }

    fn rd(&self, reg: u16) -> Result<u8> {
        self.select(reg)?;
        self.lpc.inb(self.base + 6)
    }

    fn wr(&self, reg: u16, val: u8) -> Result<()> {
        self.select(reg)?;
        self.lpc.outb(self.base + 6, val)
    }

    fn check_ch(&self, ch: usize) -> Result<()> {
        if ch >= CHANNELS {
            bail!("channel {} does not exist (1–{CHANNELS})", ch + 1);
        }
        Ok(())
    }

    fn check_writes(&self) -> Result<()> {
        if !self.writes_allowed {
            bail!("writes are disabled on {} (monitor only)", self.chip.name());
        }
        Ok(())
    }

    fn read_temps(&self, out: &mut BTreeMap<String, f32>) -> Result<()> {
        for (name, reg) in DIRECT_TEMPS {
            let t = self.rd(*reg)? as i8 as f32;
            if plausible(t) {
                out.insert((*name).to_string(), t);
            }
        }
        for (val_reg, src_reg) in SOURCED_TEMPS {
            let src = (self.rd(*src_reg)? & 0x1F) as usize;
            let label = SOURCE_LABELS[src];
            if label.is_empty() || out.contains_key(label) {
                continue;
            }
            // High byte is whole °C for both 8- and 9-bit formats.
            let t = self.rd(*val_reg)? as i8 as f32;
            if plausible(t) {
                out.insert(label.to_string(), t);
            }
        }
        Ok(())
    }
}

impl FanHardware for Nct679x {
    fn describe(&self) -> String {
        let mut s = format!("{} hardware monitor at 0x{:X}", self.chip.name(), self.base);
        if !self.writes_allowed {
            s.push_str(" (monitor only)");
        }
        for n in &self.notes {
            s.push_str("\n  note: ");
            s.push_str(n);
        }
        s
    }

    fn channel_count(&self) -> usize {
        CHANNELS
    }

    fn writes_allowed(&self) -> bool {
        self.writes_allowed
    }

    fn read(&mut self) -> Result<Snapshot> {
        let mut snap = Snapshot::default();
        {
            let _g = self.isa.lock(500)?;
            self.read_temps(&mut snap.temps)?;
            for ch in 0..CHANNELS {
                let rpm = ((self.rd(REG_RPM[ch])? as u32) << 8) | self.rd(REG_RPM[ch] + 1)? as u32;
                let rpm = if rpm == 0 || rpm >= 0xFFFF || rpm > 20_000 {
                    None
                } else {
                    Some(rpm)
                };
                let out = self.rd(REG_PWM_OUT[ch])?;
                let mode = self.rd(REG_FAN_MODE[ch])?;
                snap.channels.push(ChannelReading {
                    rpm,
                    duty_pct: fanctl_core::pwm_to_percent(out),
                    manual: mode & 0xF0 == 0,
                });
            }
        }
        {
            let _g = self.isa.lock(500)?;
            for (reg, key, label, factor) in VOLTAGES {
                let raw = self.rd(*reg)?;
                if raw == 0 || raw == 0xFF {
                    continue;
                }
                snap.extra.push(fanctl_core::hw::ExtraReading {
                    key: format!("volt/{key}"),
                    label: (*label).to_string(),
                    kind: "voltage",
                    value: raw as f32 * 0.008 * factor,
                    unit: "V",
                });
            }
        }
        if let Some(cpu) = &mut self.cpu {
            if let Ok(t) = cpu.read() {
                if plausible(t) {
                    snap.temps.insert("cpu_package".into(), t);
                }
            }
            cpu.read_extra(&mut snap.extra);
        }
        Ok(snap)
    }

    fn take_control(&mut self, ch: usize) -> Result<()> {
        self.check_ch(ch)?;
        self.check_writes()?;
        let _g = self.isa.lock(500)?;
        let mode = self.rd(REG_FAN_MODE[ch])?;
        let pwm = self.rd(REG_PWM_CMD[ch])?;
        let current_out = self.rd(REG_PWM_OUT[ch])?;
        // Saved even if it was already manual (e.g. another fan program), so we
        // put back exactly what we found.
        self.saved.entry(ch).or_insert(SavedChannel {
            index: ch,
            mode_reg: mode,
            pwm_reg: pwm,
        });
        // Manual mode, holding the speed the fan already has (no jump).
        self.wr(REG_FAN_MODE[ch], mode & 0x0F)?;
        self.wr(REG_PWM_CMD[ch], current_out)?;
        let check = self.rd(REG_FAN_MODE[ch])?;
        if check & 0xF0 != 0 {
            bail!(
                "channel {} would not switch to manual mode (read back 0x{check:02X})",
                ch + 1
            );
        }
        Ok(())
    }

    fn is_manual(&mut self, ch: usize) -> Result<bool> {
        self.check_ch(ch)?;
        let _g = self.isa.lock(500)?;
        Ok(self.rd(REG_FAN_MODE[ch])? & 0xF0 == 0)
    }

    fn set_duty(&mut self, ch: usize, pct: f32) -> Result<()> {
        self.check_ch(ch)?;
        self.check_writes()?;
        if !self.saved.contains_key(&ch) {
            bail!("channel {} is not under our control", ch + 1);
        }
        let v = fanctl_core::percent_to_pwm(pct);
        let _g = self.isa.lock(500)?;
        // Write, read back, retry once. A mismatch means something else is
        // writing this register too (another fan program, or ASUS software).
        for _ in 0..2 {
            self.wr(REG_PWM_CMD[ch], v)?;
            if self.rd(REG_PWM_CMD[ch])? == v {
                return Ok(());
            }
        }
        bail!(
            "channel {}: duty did not stick; another program may be controlling it",
            ch + 1
        )
    }

    fn release(&mut self, ch: usize) -> Result<()> {
        self.check_ch(ch)?;
        let Some(s) = self.saved.get(&ch).cloned() else {
            return Ok(());
        };
        {
            let _g = self.isa.lock(2000)?;
            self.wr(REG_PWM_CMD[ch], s.pwm_reg)?;
            self.wr(REG_FAN_MODE[ch], s.mode_reg)?;
        }
        self.saved.remove(&ch);
        Ok(())
    }

    fn release_all(&mut self) -> Result<()> {
        let mut first_err = None;
        for ch in self.saved.keys().copied().collect::<Vec<_>>() {
            if let Err(e) = self.release(ch) {
                first_err.get_or_insert(e);
            }
        }
        match first_err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    fn saved_state(&self) -> SavedState {
        SavedState::new(
            &self.chip.name(),
            self.base,
            self.saved.values().cloned().collect(),
        )
    }

    fn restore_from(&mut self, state: &SavedState) -> Result<()> {
        if state.hwm_base != self.base || state.chip != self.chip.name() {
            bail!(
                "saved settings are for {} at 0x{:X}, but this is {} at 0x{:X}; not restoring. Reboot to get BIOS fan settings back.",
                state.chip, state.hwm_base, self.chip.name(), self.base
            );
        }
        let _g = self.isa.lock(2000)?;
        for s in &state.channels {
            self.check_ch(s.index)?;
            self.wr(REG_PWM_CMD[s.index], s.pwm_reg)?;
            self.wr(REG_FAN_MODE[s.index], s.mode_reg)?;
        }
        drop(_g);
        self.saved.clear();
        Ok(())
    }
}
