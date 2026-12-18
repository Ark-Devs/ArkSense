//! Super I/O detection through PawnIO's LpcIO module.
//!
//! Standard Nuvoton sequence (public datasheets, Linux nct6775-platform.c):
//! enter config mode with 0x87,0x87 on the index port, read chip ID at 0x20/0x21,
//! select logical device 0x0B (hardware monitor), read its base at 0x60/0x61,
//! leave config mode with 0xAA. The hardware-monitor registers are then reached
//! through base+5 (index) and base+6 (data).

use super::pawnio::PawnIo;
use anyhow::{bail, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chip {
    Nct6796d,
    Nct6797d,
    Nct6798d,
    Nct6799d,
    Unknown(u16),
}

impl Chip {
    fn from_id(id: u16) -> Chip {
        match id & 0xFFF8 {
            0xD420 => Chip::Nct6796d,
            0xD450 => Chip::Nct6797d,
            0xD428 => Chip::Nct6798d,
            0xD800 => Chip::Nct6799d,
            _ => Chip::Unknown(id),
        }
    }
    pub fn name(&self) -> String {
        match self {
            Chip::Nct6796d => "Nuvoton NCT6796D".into(),
            Chip::Nct6797d => "Nuvoton NCT6797D".into(),
            Chip::Nct6798d => "Nuvoton NCT6798D".into(),
            Chip::Nct6799d => "Nuvoton NCT6799D".into(),
            Chip::Unknown(id) => format!("unknown Super I/O (ID 0x{id:04X})"),
        }
    }
    /// Register layout we use (7 channels, PWM read-back at 0xA09/0xB09 for the
    /// last two) matches the 6797D/6798D/6799D per the Linux driver and LHM.
    pub fn layout_known(&self) -> bool {
        matches!(self, Chip::Nct6797d | Chip::Nct6798d | Chip::Nct6799d)
    }
    /// The one chip this was written for (Maximus XII boards).
    pub fn is_target(&self) -> bool {
        *self == Chip::Nct6798d
    }
}

pub struct LpcIo {
    pub pio: PawnIo,
    reg_port: u16,
}

pub struct Found {
    pub chip: Chip,
    pub revision: u8,
    pub hwm_base: u16,
}

impl LpcIo {
    pub fn new(pio: PawnIo) -> Self {
        LpcIo {
            pio,
            reg_port: 0x2E,
        }
    }

    pub fn outb(&self, port: u16, val: u8) -> Result<()> {
        self.pio
            .execute("ioctl_pio_outb", &[port as i64, val as i64], 0)
            .map(|_| ())
    }
    pub fn inb(&self, port: u16) -> Result<u8> {
        Ok(self.pio.execute("ioctl_pio_inb", &[port as i64], 1)?[0] as u8)
    }
    fn sio_inb(&self, reg: u8) -> Result<u8> {
        Ok(self.pio.execute("ioctl_superio_inb", &[reg as i64], 1)?[0] as u8)
    }
    fn sio_outb(&self, reg: u8, val: u8) -> Result<()> {
        self.pio
            .execute("ioctl_superio_outb", &[reg as i64, val as i64], 0)
            .map(|_| ())
    }
    fn sio_inw(&self, reg: u8) -> Result<u16> {
        Ok(((self.sio_inb(reg)? as u16) << 8) | self.sio_inb(reg + 1)? as u16)
    }

    /// Look for a Nuvoton chip at 0x2E, then 0x4E. Caller must hold the ISA mutex.
    pub fn detect(&mut self) -> Result<Found> {
        for slot in 0..2i64 {
            self.pio.execute("ioctl_select_slot", &[slot], 0)?;
            self.reg_port = if slot == 0 { 0x2E } else { 0x4E };
            // Enter Nuvoton/Winbond extended function mode.
            self.outb(self.reg_port, 0x87)?;
            self.outb(self.reg_port, 0x87)?;
            let id = self.sio_inw(0x20)?;
            if id == 0 || id == 0xFFFF {
                self.outb(self.reg_port, 0xAA)?;
                continue;
            }
            let chip = Chip::from_id(id);
            if let Chip::Unknown(_) = chip {
                // Not a Nuvoton we know. Leave it alone.
                self.outb(self.reg_port, 0xAA)?;
                continue;
            }
            let revision = (id & 0x07) as u8;
            // NCT679x: hardware monitor I/O space can be locked (CR28 bit 4).
            // Linux and LHM clear it so the monitor registers can be read.
            let lock = self.sio_inb(0x28)?;
            if lock & 0x10 != 0 {
                self.sio_outb(0x28, lock & !0x10)?;
            }
            // Logical device 0x0B = hardware monitor.
            self.sio_outb(0x07, 0x0B)?;
            let enabled = self.sio_inb(0x30)? & 0x01 != 0;
            let base = self.sio_inw(0x60)? & 0xFFF8;
            // Let LpcIO learn the chip's port ranges so pio_inb/outb are allowed there.
            self.pio.execute("ioctl_find_bars", &[], 0)?;
            self.outb(self.reg_port, 0xAA)?;
            if !enabled {
                bail!(
                    "{} found, but its hardware monitor is disabled by the BIOS",
                    chip.name()
                );
            }
            if base == 0 || base == 0xFFF8 {
                bail!(
                    "{} found, but its hardware monitor has no I/O address",
                    chip.name()
                );
            }
            return Ok(Found {
                chip,
                revision,
                hwm_base: base,
            });
        }
        bail!("no supported Nuvoton Super I/O chip found at 0x2E or 0x4E")
    }
}
