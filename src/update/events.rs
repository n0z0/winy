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

/// Made when Winy is installed, as Microsoft advises: a source that was made a moment ago may not be known yet. `event` makes it only
/// where an older Winy did not.
pub(super) fn know_source() {
    // eventcreate.exe of Windows carries a message "%1" for each number up to 1000: no message file of our own is needed
    if i18n::reg::get_text(SOURCE, "EventMessageFile").is_some() {
        return;
    }
    for (name, kind, data) in [("EventMessageFile", "REG_EXPAND_SZ", r"%SystemRoot%\System32\eventcreate.exe"), ("TypesSupported", "REG_DWORD", "7")] {
        if let Err(e) = run("reg", &["add", SOURCE, "/v", name, "/t", kind, "/d", data, "/f"]) {
            log(&format!("event log: {e}"));
        }
    }
}

/// The newest event of Winy, by its number in the log. None: Windows gave no answer.
fn newest() -> Option<String> {
    let text = out("wevtutil", &["qe", "Application", "/q:*[System[Provider[@Name='Winy']]]", "/c:1", "/rd:true", "/f:xml"]).ok()?;
    Some(text.split_once("<EventRecordID>").and_then(|t| t.1.split_once('<')).map_or(String::new(), |t| t.0.into()))
}

/// False when it did not get into the event log; install.log then says why. Measured: now and then Windows takes the first one of a PC
/// and it is not in the log afterwards. So it is looked for, and written again.
pub(crate) fn event(what: Event, text: &str) -> bool {
    use windows_sys::Win32::System::EventLog::{EVENTLOG_INFORMATION_TYPE, EVENTLOG_WARNING_TYPE};
    know_source();
    let level = if matches!(what, Event::Updated | Event::UpdatesOn) { EVENTLOG_INFORMATION_TYPE } else { EVENTLOG_WARNING_TYPE };
    let (before, wait) = (newest(), |ms| std::thread::sleep(std::time::Duration::from_millis(ms)));
    for _ in 0..3 {
        match report(level, what as u32, text) {
            Err(e) => log(&format!("event log: number {} was not taken, error {e}", what as u32)),
            Ok(()) if before.is_none() => return true,
            Ok(()) => {
                for _ in 0..20 {
                    if newest().is_some_and(|n| Some(n) != before) {
                        return true;
                    }
                    wait(500);
                }
                log(&format!("event log: number {} was taken and is not there", what as u32));
            }
        }
        wait(1000);
    }
    false
}

fn report(level: u16, id: u32, text: &str) -> Result<(), u32> {
    use windows_sys::Win32::{Foundation::GetLastError, System::EventLog::{DeregisterEventSource, RegisterEventSourceW, ReportEventW}};
    let (source, text) = (wide("Winy"), wide(text));
    unsafe {
        let to = RegisterEventSourceW(null(), source.as_ptr());
        if to.is_null() {
            return Err(GetLastError());
        }
        let taken = if ReportEventW(to, level, 0, id, null_mut(), 1, 0, &text.as_ptr(), null()) != 0 { Ok(()) } else { Err(GetLastError()) };
        DeregisterEventSource(to);
        taken
    }
}

/// With the last component Winy's name leaves the event log too; what was written there stays.
pub(super) fn forget_source() {
    let _ = run("reg", &["delete", SOURCE, "/f"]);
}
