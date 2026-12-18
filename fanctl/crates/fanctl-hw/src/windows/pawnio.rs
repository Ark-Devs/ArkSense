//! Minimal client for the PawnIO driver (`\\?\GLOBALROOT\Device\PawnIO`).
//!
//! Protocol (from PawnIO's public headers and LibreHardwareMonitor's client):
//! * open the device, then `IOCTL_PIO_LOAD_BINARY` with a signed module's bytes;
//!   the module stays loaded for that handle only.
//! * `IOCTL_PIO_EXECUTE_FN`: input is a 32-byte NUL-padded function name followed
//!   by i64 arguments; output is i64 results.

use super::wide;
use anyhow::{bail, Context, Result};
use std::path::Path;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;

const DEVICE_TYPE: u32 = 41394 << 16;
const IOCTL_PIO_LOAD_BINARY: u32 = DEVICE_TYPE | (0x821 << 2);
const IOCTL_PIO_EXECUTE_FN: u32 = DEVICE_TYPE | (0x841 << 2);
const FN_NAME_LENGTH: usize = 32;

pub struct PawnIo {
    handle: HANDLE,
    module: String,
}

// The handle is only used behind &mut self or our own Mutex.
unsafe impl Send for PawnIo {}

impl PawnIo {
    /// Open the driver and load one module file.
    pub fn load(module_path: &Path) -> Result<Self> {
        let module = module_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let bin = std::fs::read(module_path)
            .with_context(|| format!("reading PawnIO module {}", module_path.display()))?;
        let name = wide(r"\\?\GLOBALROOT\Device\PawnIO");
        let handle = unsafe {
            CreateFileW(
                name.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                std::ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            let err = unsafe { GetLastError() };
            match err {
                2 | 3 => bail!("PawnIO driver is not installed (or not running). Install it from https://pawnio.eu and reboot if asked."),
                5 => bail!("access denied opening PawnIO. Run as administrator."),
                e => bail!("could not open the PawnIO driver (Windows error {e})"),
            }
        }
        let me = PawnIo {
            handle,
            module: module.clone(),
        };
        let ok = unsafe {
            DeviceIoControl(
                me.handle,
                IOCTL_PIO_LOAD_BINARY,
                bin.as_ptr().cast(),
                bin.len() as u32,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            bail!("PawnIO refused to load {module} (Windows error {err}). Use the signed .bin from the official PawnIO.Modules release that matches your PawnIO version.");
        }
        Ok(me)
    }

    /// Call a module function. Returns its i64 outputs.
    pub fn execute(&self, func: &str, args: &[i64], out_len: usize) -> Result<Vec<i64>> {
        let mut input = vec![0u8; FN_NAME_LENGTH + args.len() * 8];
        let n = func.len().min(FN_NAME_LENGTH - 1);
        input[..n].copy_from_slice(&func.as_bytes()[..n]);
        for (i, a) in args.iter().enumerate() {
            input[FN_NAME_LENGTH + i * 8..FN_NAME_LENGTH + i * 8 + 8]
                .copy_from_slice(&a.to_le_bytes());
        }
        let mut output = vec![0u8; out_len * 8];
        let mut read: u32 = 0;
        let ok = unsafe {
            DeviceIoControl(
                self.handle,
                IOCTL_PIO_EXECUTE_FN,
                input.as_ptr().cast(),
                input.len() as u32,
                if out_len == 0 {
                    std::ptr::null_mut()
                } else {
                    output.as_mut_ptr().cast()
                },
                output.len() as u32,
                &mut read,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            bail!("{}::{func} failed (Windows error {err})", self.module);
        }
        let got = (read as usize / 8).min(out_len);
        if got < out_len {
            bail!(
                "{}::{func} returned {got} values, expected {out_len}",
                self.module
            );
        }
        Ok(output
            .chunks_exact(8)
            .take(got)
            .map(|c| i64::from_le_bytes(c.try_into().unwrap()))
            .collect())
    }
}

impl Drop for PawnIo {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.handle) };
    }
}
