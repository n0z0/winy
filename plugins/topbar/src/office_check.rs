//! Answers the browsers that ask before an upload (`common::office_check`), once the office folders are named, and says why a file did not go.
use super::*;
use winy_common::{lend, office_check::{self, Verdict, say, wire}};

/// The last browser that was told no, for `tell`.
static SAY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn text(r: &wire::Request, v: Verdict) -> String {
    let file = r.path.as_deref().and_then(|p| p.rsplit(['\\', '/']).next()).unwrap_or_default();
    format!("{file}\n{}", if v == Verdict::Refuse { say::refused(&r.url) } else { say::unsure(&r.url) })
}

/// Starts it once, at the first office folder. The threads stay when the last one is taken away: they only wait.
pub(crate) fn follow(bar: HWND) {
    static ON: AtomicBool = AtomicBool::new(false);
    if lend::folders().is_empty() || ON.swap(true, Relaxed) {
        return;
    }
    let bar = bar as isize;
    let told = move |r: &wire::Request, v: Verdict| {
        *SAY.lock().unwrap() = Some(text(r, v));
        unsafe { PostMessageW(bar as HWND, LEND, 0, super::lend::REFUSED as LPARAM) };
    };
    // without the rights of an administrator, as in the borrowed account, there is nothing to try again
    office_check::serve(told);
}

pub(crate) fn said() -> Option<String> {
    SAY.lock().unwrap().take()
}
