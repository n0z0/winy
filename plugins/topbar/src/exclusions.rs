//! A notice when Microsoft Defender is told not to check something dangerous (`common::exclusions`), also when that was done before
//! Winy came. A thread sleeps until Windows says that the exclusions changed: no polling. Only in an elevated bar: Windows shows
//! them to nobody else.
use super::*;
use std::{sync::Mutex, time::Duration};
use windows_sys::Win32::{Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT}, System::{Registry::*, Threading::{CreateEventW, INFINITE, WaitForMultipleObjects, WaitForSingleObject}}};
use winy_common::{exclusions::{self, Entry, List}, notices::{self, Kind, Notice}};

/// After the notices of `autoruns`, which begin at 60 s.
const AFTER_START: Duration = Duration::from_secs(90);
/// Several are written in a row: they become one notice.
const SETTLE: Duration = Duration::from_secs(10);
const AGAIN: Duration = Duration::from_secs(5);
/// Asked again whether Defender is back, only while something waits for it. Soon at first, as it is away for seconds when it puts a new
/// version of itself in place; the time doubles, as another antivirus may be there for good.
const WAIT: Duration = Duration::from_secs(30);
const LONGEST: Duration = Duration::from_secs(4 * 60 * 60);
const SHOWN: usize = 4;
const DEFENDER: &str = r"root\Microsoft\Windows\Defender";

static NEW: Mutex<Vec<Notice>> = Mutex::new(Vec::new());

/// Waits for changes for as long as the bar runs.
pub(crate) fn start(bar: HWND) {
    if !winy_common::proc::elevated() {
        return;
    }
    let bar = bar as usize;
    shared::spawn(move || unsafe {
        std::thread::sleep(AFTER_START);
        watch(bar as HWND);
    });
}

unsafe fn watch(bar: HWND) {
    let mut on: Vec<(HKEY, HANDLE)> = vec![];
    for path in exclusions::WATCH {
        let mut k = null_mut();
        let sub = path.trim_start_matches(r"HKLM\");
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, wide(sub).as_ptr(), 0, KEY_NOTIFY, &mut k) == 0 {
            on.push((k, CreateEventW(null(), 0, 0, null())));
        }
    }
    let arm = |w: &(HKEY, HANDLE)| _ = RegNotifyChangeKeyValue(w.0, 1, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, w.1, 1);
    on.iter().for_each(arm); // before the look, so that nothing is missed in between
    let (events, mut gone, mut wait) = (on.iter().map(|w| w.1).collect::<Vec<_>>(), exclusions::Gone::default(), WAIT);
    loop {
        let waits = look(bar, &mut gone);
        if events.is_empty() {
            return; // the next start looks again
        }
        let ms = if waits { wait.as_millis() as u32 } else { INFINITE };
        let hit = WaitForMultipleObjects(events.len() as u32, events.as_ptr(), 0, ms);
        if hit == WAIT_TIMEOUT {
            wait = (wait * 2).min(LONGEST);
            continue;
        }
        let hit = hit.wrapping_sub(WAIT_OBJECT_0) as usize;
        if hit >= on.len() {
            return;
        }
        wait = WAIT;
        std::thread::sleep(SETTLE);
        for (i, w) in on.iter().enumerate() {
            if i == hit || WaitForSingleObject(w.1, 0) == WAIT_OBJECT_0 {
                arm(w);
            }
        }
    }
}

/// Another antivirus or a Defender that is switched off: its exclusions mean nothing now. Asked only when there is something to tell.
fn defender_checks() -> bool {
    let on = wmi::int(DEFENDER, "SELECT RealTimeProtectionEnabled FROM MSFT_MpComputerStatus", "RealTimeProtectionEnabled").is_some_and(|v| v != 0);
    // a property of newer versions: asked on its own, or the whole question would fail
    let mode = wmi::string(DEFENDER, "SELECT AMRunningMode FROM MSFT_MpComputerStatus", "AMRunningMode").unwrap_or_default();
    on && !["Passive", "EDR", "Not running"].iter().any(|m| mode.contains(m))
}

/// True when there is something to tell for which Defender has to be back first.
unsafe fn look(bar: HWND, gone: &mut exclusions::Gone) -> bool {
    let mut now = exclusions::dangerous();
    gone.look(&now);
    if !exclusions::is_news(&now) {
        return false;
    }
    if !defender_checks() {
        return true; // not remembered
    }
    // Settings may be taking one out just now, or putting it back
    std::thread::sleep(AGAIN);
    let still = exclusions::dangerous();
    now.retain(|e| still.iter().any(|s| s.0 == e.0));
    let new: Vec<Notice> = exclusions::untold(&now).iter().map(noticed).collect();
    if !new.is_empty() {
        notices::add(&new); // kept, whether it can be shown now or not
        NEW.lock().unwrap().extend(new);
        PostMessageW(bar, EXCLUSIONS, 0, 0);
    }
    false
}

fn noticed(e: &Entry) -> Notice {
    Notice { how: e.list.code().into(), command: if e.policy { "policy".into() } else { String::new() }, ..Notice::new(Kind::Exclusion, &e.value, "") }
}

fn text(new: &[Notice]) -> String {
    let mut out = vec![exclusions::head().to_string()];
    out.extend(new.iter().take(SHOWN).map(|n| exclusions::text(List::from_code(&n.how).unwrap_or(List::Path), &n.name).chars().take(80).collect()));
    if new.len() > SHOWN {
        out.push(format!("+ {}", new.len() - SHOWN));
    }
    out.push(exclusions::was_it_you().into());
    out.join("\n")
}

/// Nothing waits any more: it was read on the page.
pub(crate) fn seen() {
    NEW.lock().unwrap().clear();
}

/// EXCLUSIONS: told now, or later when nothing may pop up.
pub(crate) unsafe fn notice(bar: HWND) {
    let new = NEW.lock().unwrap().clone();
    if new.is_empty() {
        return;
    }
    noticed::sync(bar);
    if !noticed::asked_for() || noticed::tell(bar, text(&new)) {
        NEW.lock().unwrap().retain(|e| !new.contains(e));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_notice_names_them_all() {
        let n = |list: List, v: &str| noticed(&Entry { list, value: v.into(), policy: false });
        let t = text(&[n(List::Path, r"C:\"), n(List::Process, "powershell.exe"), n(List::Process, "AddInProcess.exe")]);
        assert_eq!(t.lines().count(), 5, "{t}");
        assert!(t.contains("C:") && t.contains("AddInProcess.exe"), "{t}");
        assert!(text(&vec![n(List::Extension, "exe"); 6]).contains("\n+ 2\n"));
    }
}
