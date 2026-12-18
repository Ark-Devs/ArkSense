//! Owning the hardware safely.
//!
//! A [`Session`] wraps the hardware and makes sure every channel we touched goes
//! back to its BIOS settings when we stop, however we stop:
//!
//! * normal exit / `Drop` (also runs while a panic unwinds),
//! * Ctrl+C, closing the console window, log-off and shutdown (Windows console
//!   control handler),
//! * a panic on another thread (panic hook).
//!
//! It also writes the saved BIOS values to disk as soon as we take a channel, so
//! if the process is killed outright (Task Manager, power loss mid-run) the next
//! start, or `fanctl restore`, can still put them back.
//!
//! What it can't cover: a hard kill leaves the fans at the last duty we set until
//! the next start or reboot (the chip itself has no watchdog).

use anyhow::Result;
use fanctl_core::hw::FanHardware;
use fanctl_core::state::{state_path, SavedState};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub type SharedHw = Arc<Mutex<Box<dyn FanHardware>>>;

/// Set by Ctrl+C / close / shutdown / panic. Loops should check it and stop.
pub static STOP: AtomicBool = AtomicBool::new(false);
/// The hardware of the live session, for the Ctrl/close handler and panic hook.
static ACTIVE: Mutex<Option<SharedHw>> = Mutex::new(None);

fn active() -> Option<SharedHw> {
    match ACTIVE.try_lock() {
        Ok(g) => g.clone(),
        Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner().clone(),
        Err(std::sync::TryLockError::WouldBlock) => None,
    }
}

pub fn lock(hw: &SharedHw) -> MutexGuard<'_, Box<dyn FanHardware>> {
    hw.lock().unwrap_or_else(|e| e.into_inner())
}

/// Give everything back and delete the state file. Best effort, never panics.
fn restore_shared(hw: &SharedHw, wait: Duration) -> bool {
    let start = Instant::now();
    loop {
        match hw.try_lock() {
            Ok(mut g) => return restore_locked(&mut g),
            Err(std::sync::TryLockError::Poisoned(p)) => {
                return restore_locked(&mut p.into_inner())
            }
            Err(std::sync::TryLockError::WouldBlock) => {
                if start.elapsed() > wait {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

fn restore_locked(hw: &mut Box<dyn FanHardware>) -> bool {
    match hw.release_all() {
        Ok(()) => {
            SavedState::delete(&state_path());
            true
        }
        Err(e) => {
            eprintln!("fanctl: could not restore BIOS fan control: {e:#}. Run `fanctl restore` or reboot.");
            false
        }
    }
}

pub struct Session {
    hw: SharedHw,
}

impl Session {
    /// Take ownership of the hardware. If a previous run left saved BIOS
    /// settings behind (it crashed or was killed), they are restored first.
    pub fn start(hw: Box<dyn FanHardware>) -> Result<(Session, Option<String>)> {
        let hw: SharedHw = Arc::new(Mutex::new(hw));
        let mut recovered = None;
        if let Some(stale) = SavedState::load(&state_path())? {
            if !stale.is_empty() {
                lock(&hw).restore_from(&stale)?;
                recovered = Some(format!(
                    "The last run did not exit cleanly. Restored BIOS settings for {} channel(s).",
                    stale.channels.len()
                ));
            }
            SavedState::delete(&state_path());
        }
        *ACTIVE.lock().unwrap_or_else(|e| e.into_inner()) = Some(hw.clone());
        install_handlers();
        Ok((Session { hw }, recovered))
    }

    pub fn hw(&self) -> &SharedHw {
        &self.hw
    }

    /// Put a channel in manual mode and write the saved BIOS values to disk.
    pub fn take(&self, ch: usize) -> Result<()> {
        let mut g = lock(&self.hw);
        g.take_control(ch)?;
        g.saved_state().save(&state_path())?;
        Ok(())
    }

    pub fn set(&self, ch: usize, pct: f32) -> Result<()> {
        lock(&self.hw).set_duty(ch, pct)
    }

    pub fn release_all(&self) -> Result<()> {
        let mut g = lock(&self.hw);
        g.release_all()?;
        SavedState::delete(&state_path());
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        restore_shared(&self.hw, Duration::from_secs(3));
        let mut a = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
        if a.as_ref().is_some_and(|h| Arc::ptr_eq(h, &self.hw)) {
            *a = None;
        }
    }
}

fn install_handlers() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            STOP.store(true, Ordering::SeqCst);
            if let Some(hw) = active() {
                // If this thread holds the lock, WouldBlock → the unwinding Session
                // drop will restore instead. Don't wait.
                restore_shared(&hw, Duration::from_millis(0));
            }
            prev(info);
        }));
        #[cfg(windows)]
        console::install();
    });
}

#[cfg(windows)]
mod console {
    use super::*;
    use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;

    const CTRL_C_EVENT: u32 = 0;
    const CTRL_BREAK_EVENT: u32 = 1;

    unsafe extern "system" fn handler(kind: u32) -> i32 {
        STOP.store(true, Ordering::SeqCst);
        match kind {
            // Let the main loop exit and restore normally.
            CTRL_C_EVENT | CTRL_BREAK_EVENT => 1,
            // Close / logoff / shutdown: Windows ends the process soon after we
            // return, so restore right here.
            _ => {
                if let Some(hw) = active() {
                    restore_shared(&hw, Duration::from_secs(2));
                }
                1
            }
        }
    }

    pub fn install() {
        unsafe { SetConsoleCtrlHandler(Some(handler), 1) };
    }
}

/// For GUI apps without a console: call on WM_ENDSESSION.
pub fn restore_now() {
    STOP.store(true, Ordering::SeqCst);
    if let Some(hw) = active() {
        restore_shared(&hw, Duration::from_secs(2));
    }
}
