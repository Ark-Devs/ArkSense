//! Software button bindings for any mouse: the middle button and the two side
//! buttons can play a recorded key macro instead of their usual job. A low-level
//! mouse hook sees the press, swallows it and plays the macro with SendInput.
//! Nothing is installed and nothing touches the mouse itself.

use arklight_core::config::MacroStep;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// 1 = middle, 4 = back, 5 = forward.
static BINDS: Mutex<BTreeMap<u8, Vec<MacroStep>>> = Mutex::new(BTreeMap::new());

pub fn set(buttons: &BTreeMap<String, Vec<MacroStep>>) {
    let mut m = BTreeMap::new();
    for (k, v) in buttons {
        let b = match k.as_str() {
            "middle" => 1,
            "back" => 4,
            "forward" => 5,
            _ => continue,
        };
        if !v.is_empty() {
            m.insert(b, v.clone());
        }
    }
    *BINDS.lock().unwrap_or_else(|e| e.into_inner()) = m;
}

#[cfg(windows)]
mod imp {
    use super::BINDS;
    use arklight_core::config::MacroStep;
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetMessageW, SetWindowsHookExW, MSG, MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_XBUTTONDOWN, WM_XBUTTONUP,
    };

    const LLMHF_INJECTED: u32 = 1;

    fn play(steps: Vec<MacroStep>) {
        std::thread::spawn(move || {
            for s in steps {
                let input = INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT { wVk: s.vk, wScan: 0, dwFlags: if s.down { 0 } else { KEYEVENTF_KEYUP }, time: 0, dwExtraInfo: 0 },
                    },
                };
                unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) };
                if s.delay_ms > 0 {
                    std::thread::sleep(std::time::Duration::from_millis(s.delay_ms.min(10_000) as u64));
                }
            }
        });
    }

    unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let info = &*(lparam as *const MSLLHOOKSTRUCT);
            if info.flags & LLMHF_INJECTED == 0 {
                let msg = wparam as u32;
                let button = match msg {
                    WM_MBUTTONDOWN | WM_MBUTTONUP => Some(1u8),
                    WM_XBUTTONDOWN | WM_XBUTTONUP => match (info.mouseData >> 16) & 0xffff {
                        1 => Some(4),
                        2 => Some(5),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(b) = button {
                    let steps = BINDS.lock().ok().and_then(|m| m.get(&b).cloned());
                    if let Some(steps) = steps {
                        if msg == WM_MBUTTONDOWN || msg == WM_XBUTTONDOWN {
                            play(steps);
                        }
                        return 1; // swallow the press and the release
                    }
                }
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    pub fn spawn() {
        std::thread::Builder::new()
            .name("arksense-mousehook".into())
            .spawn(|| unsafe {
                let h = SetWindowsHookExW(WH_MOUSE_LL, Some(hook), GetModuleHandleW(std::ptr::null()), 0);
                if h.is_null() {
                    log::warn!("mouse button hook could not start");
                    return;
                }
                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
            })
            .expect("mouse hook thread");
    }
}

#[cfg(windows)]
pub use imp::spawn;

#[cfg(not(windows))]
pub fn spawn() {}
