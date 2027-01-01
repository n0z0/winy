//! The keys of the tabs work wherever the keyboard is in the window: the list, the address, the panes at its sides. Only the list had
//! the next tab before: after a click into the address Ctrl+W still closed tabs and Ctrl+Tab no longer changed them.
use super::keys::allow_close_tab_globally;
use crate::*;

/// True: the key was one of them.
pub(crate) unsafe fn tab_key(h: HWND, list: HWND, msg: &MSG) -> bool {
    use winy_common::shortcuts::{Action, current_mods, get};
    let mods = current_mods();
    if !allow_close_tab_globally(msg.hwnd == list, mods) { return false; } // not what is typed into a box
    let is = |a| get(a).matches(mods, msg.wParam as u32);
    let first = msg.lParam & (1 << 30) == 0; // not held
    if is(Action::ExplorerCloseTab) { if first { tab_close(h); } }
    else if is(Action::ExplorerReopenTab) { if first { tab_reopen(h); } }
    else if is(Action::ExplorerNextTab) { tab_next(h, first); }
    else { return false; }
    true
}
