//! The Windows Event Log (Application, source "Winy"), for whoever looks after many PCs. In English on every PC: these lines are
//! read by tools. The numbers stay as they are once released (docs/company.md lists them).
use super::*;

const SOURCE: &str = r"HKLM\SYSTEM\CurrentControlSet\Services\EventLog\Application\Winy";

#[derive(Clone, Copy)]
pub(crate) enum Event {
    Updated = 1,
    UpdatesOff = 2,
    UpdatesOn = 3,
    AsksFirst = 4,
    Failing = 5,
    Refused = 6,
    Critical = 7,
    StillOld = 8,
    Again = 9,
}

pub(crate) fn event(what: Event, text: &str) {
    use windows_sys::Win32::System::EventLog::{DeregisterEventSource, EVENTLOG_INFORMATION_TYPE, EVENTLOG_WARNING_TYPE, RegisterEventSourceW, ReportEventW};
    // eventcreate.exe of Windows carries a message "%1" for each number up to 1000: no message file of our own is needed
    if i18n::reg::get_text(SOURCE, "EventMessageFile").is_none() {
        let _ = run("reg", &["add", SOURCE, "/v", "EventMessageFile", "/t", "REG_EXPAND_SZ", "/d", r"%SystemRoot%\System32\eventcreate.exe", "/f"]);
        let _ = run("reg", &["add", SOURCE, "/v", "TypesSupported", "/t", "REG_DWORD", "/d", "7", "/f"]);
    }
    let level = if matches!(what, Event::Updated | Event::UpdatesOn) { EVENTLOG_INFORMATION_TYPE } else { EVENTLOG_WARNING_TYPE };
    let (source, text) = (wide("Winy"), wide(text));
    unsafe {
        let log = RegisterEventSourceW(null(), source.as_ptr());
        if !log.is_null() {
            ReportEventW(log, level, 0, what as u32, null_mut(), 1, 0, &text.as_ptr(), null());
            DeregisterEventSource(log);
        }
    }
}

/// With the last component Winy's name leaves the event log too; what was written there stays.
pub(super) fn forget_source() {
    let _ = run("reg", &["delete", SOURCE, "/f"]);
}
