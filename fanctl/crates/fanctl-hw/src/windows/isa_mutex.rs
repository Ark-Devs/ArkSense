//! The shared ISA bus mutex. HWiNFO, LibreHardwareMonitor, AIDA64, FanControl
//! and others take `Global\Access_ISABUS.HTP.Method` before touching Super I/O
//! ports, so two programs never interleave a multi-step register access.

use super::wide;
use anyhow::{bail, Result};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, OpenMutexW, ReleaseMutex, WaitForSingleObject,
};

const SYNCHRONIZE: u32 = 0x0010_0000;
const MUTEX_MODIFY_STATE: u32 = 0x0001;
const WAIT_OBJECT_0: u32 = 0;
const WAIT_ABANDONED: u32 = 0x80;

pub struct IsaMutex(HANDLE);
unsafe impl Send for IsaMutex {}

impl IsaMutex {
    pub fn open() -> Result<Self> {
        let name = wide(r"Global\Access_ISABUS.HTP.Method");
        let mut h = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if h.is_null() {
            // Another program created it with a stricter ACL: open the existing one.
            h = unsafe { OpenMutexW(SYNCHRONIZE | MUTEX_MODIFY_STATE, 0, name.as_ptr()) };
        }
        if h.is_null() {
            bail!("could not open the ISA bus mutex");
        }
        Ok(IsaMutex(h))
    }

    /// Take the lock, waiting up to `timeout_ms`. Released when the guard drops
    /// (on the same thread, as Windows requires).
    pub fn lock(&self, timeout_ms: u32) -> Result<IsaGuard<'_>> {
        let r = unsafe { WaitForSingleObject(self.0, timeout_ms) };
        if r == WAIT_OBJECT_0 || r == WAIT_ABANDONED {
            Ok(IsaGuard(self))
        } else {
            bail!("timed out waiting for the ISA bus mutex (another sensor program is holding it)")
        }
    }
}

impl Drop for IsaMutex {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub struct IsaGuard<'a>(&'a IsaMutex);

impl Drop for IsaGuard<'_> {
    fn drop(&mut self) {
        unsafe { ReleaseMutex((self.0).0) };
    }
}
