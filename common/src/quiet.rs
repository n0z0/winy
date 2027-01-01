//! "Do not disturb": one switch for everything Winy shows by itself, kept as a file that is there while it is on.
//! The notification centre (wintools) and the bar's quick settings turn the same one.
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, PostMessageW, RegisterWindowMessageW};

fn flag() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Winy\notifications.quiet"))
}

pub fn on() -> bool {
    flag().is_some_and(|p| p.exists())
}

/// Turns it on or off and tells the other programs.
pub fn set(on: bool) {
    let Some(p) = flag() else { return };
    let _ = if on { crate::as_user::write(&p, b"") } else { crate::as_user::remove(&p) };
    unsafe { PostMessageW(HWND_BROADCAST, msg(), 0, 0) };
}

/// The broadcast message a window gets when the switch was turned: ask `on()` again.
pub fn msg() -> u32 {
    static M: AtomicU32 = AtomicU32::new(0);
    match M.load(Relaxed) {
        0 => {
            let n: Vec<u16> = "WinyQuietChanged\0".encode_utf16().collect();
            let m = unsafe { RegisterWindowMessageW(n.as_ptr()) };
            M.store(m, Relaxed);
            m
        }
        m => m,
    }
}
