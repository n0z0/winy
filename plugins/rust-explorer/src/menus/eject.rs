//! "Safely remove" in the menu of a USB drive (`common::removable`), in the left pane and in This PC.
use super::*;
use winy_common::removable::{self, Disk};

pub(crate) const MENU_EJECT: u32 = 0x9023;

/// The disk to take out when the menu is that of a drive.
pub(crate) fn eject_of(paths: &[PathBuf]) -> Option<Disk> {
    let [p] = paths else { return None };
    if desk() { None } else { removable::of(p) }
}

pub(crate) fn eject_label() -> &'static str { removable::title() }

/// This window leaves the drive first: it must not be the one that uses it. The rest takes some seconds, on a thread.
pub(crate) fn eject(h: HWND, disk: Disk) {
    if jobs::uses(|p| disk.holds(p)) { return crate::undo::warn_busy(h); }
    if disk.holds(&cur_dir()) { go(h, THIS_PC.into()); }
    let h = h as isize;
    std::thread::spawn(move || {
        let (out, text) = disk.take_out();
        unsafe { MessageBoxW(h as HWND, w(&text).as_ptr(), w("Winy Explorer").as_ptr(), if out { MB_ICONINFORMATION } else { MB_ICONWARNING }) };
    });
}
