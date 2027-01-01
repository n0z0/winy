//! ShellAppRuntime: Windows' own stand-in for what Explorer hosts for Store apps (Calculator, Settings). Without it and without
//! Explorer their activation fails with "Class not registered" or a hidden window (#242).
use super::explorer::{explorer_shell, mark_autostart_done, mark_session, session_marked, settings_shell, wait};
use crate::{proc, reg};
use std::{path::PathBuf, time::Duration};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;

/// How long it may take to put up its shell window; before the Windows update of December 2026 it never does.
const SHOWS_IN: Duration = Duration::from_secs(20);
/// The mark of a session in which it had that time and did not.
const NEVER_SHOWS: &str = "WinyRuntimeNoShell";

/// Whether Winy stands in for Explorer as the desktop (`rs-shell`'s `DesktopPolicy`).
pub fn explorer_replaced() -> bool {
    let on = |name| reg::get_dword(r"HKCU\Software\rs-shell", name) == Some(1);
    on("ReplaceExplorer") && !on("NativeDesktop")
}

fn session(pid: u32) -> Option<u32> {
    let mut s = 0;
    (unsafe { ProcessIdToSessionId(pid, &mut s) } != 0).then_some(s)
}

/// The one of this session: somebody else who is signed in has their own.
fn running() -> Option<u32> {
    let mine = session(std::process::id());
    proc::pids("ShellAppRuntime.exe").into_iter().find(|&p| session(p) == mine)
}

/// How long it has been running.
fn age(pid: u32) -> Option<Duration> {
    let born = crate::install::running_since_100ns(pid)??; // since 1601
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()? + Duration::from_secs(11_644_473_600);
    Some(now.saturating_sub(Duration::from_nanos(born) * 100))
}

/// What [`start_runtime`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runtime {
    /// Explorer is the shell: it is not needed.
    Explorer,
    /// This Windows has none.
    Missing,
    Running,
    Started,
    Failed,
}

/// Starts it with the user's normal token, unless it runs or Explorer is the shell. Any other shell window (the bar's, our
/// desktop's) hosts no Store apps. `autostart_done` leaves the marks that the Run keys were handled: without them it runs those itself.
pub fn start_runtime(autostart_done: impl FnOnce()) -> Runtime {
    if explorer_shell() {
        return Runtime::Explorer;
    }
    let Some(exe) = std::env::var_os("SystemRoot").map(|root| PathBuf::from(root).join(r"System32\ShellAppRuntime.exe")).filter(|p| p.is_file()) else { return Runtime::Missing };
    if running().is_some() {
        return Runtime::Running;
    }
    autostart_done();
    if crate::launch::executable_args(&exe, &[]) { Runtime::Started } else { Runtime::Failed }
}

/// Before Explorer is started only to show a page of Settings: the runtime, which is meant to run anyway, can do that too, and our
/// desktop stays. True when it is the shell now. Only while Explorer is replaced; otherwise it would keep Explorer from the desktop.
pub(super) fn runtime_instead() -> bool {
    if !explorer_replaced() {
        return false;
    }
    let mine = session(std::process::id());
    // at sign-in Explorer is still on its way, and is the shell for a while
    if proc::shell_explorers().into_iter().any(|p| session(p) == mine) {
        wait(tenths(SHOWS_IN), settings_shell);
        return settings_shell();
    }
    if session_marked(NEVER_SHOWS) {
        return false;
    }
    let old = running().and_then(age);
    let found = start_runtime(|| {
        // tied to the shell that is gone: what it frames would stay hidden (see `run`)
        proc::pids("ApplicationFrameHost.exe").into_iter().filter(|&p| session(p) == mine).for_each(proc::kill);
        mark_autostart_done();
    });
    wait(tenths(time_left(found, old)), settings_shell);
    let up = settings_shell();
    if up {
        std::thread::sleep(Duration::from_secs(1)); // what is behind the window comes after it, as with Explorer
    } else if matches!(found, Runtime::Running | Runtime::Started) {
        mark_session(NEVER_SHOWS); // lending Explorer ends the runtime: each page would wait for a new one
    }
    up
}

fn tenths(t: Duration) -> u32 {
    (t.as_millis() / 100) as u32
}

/// How long its shell window may still take; `old` is the age of the one that ran already.
fn time_left(found: Runtime, old: Option<Duration>) -> Duration {
    match found {
        Runtime::Explorer | Runtime::Started => SHOWS_IN,
        Runtime::Running => SHOWS_IN.saturating_sub(old.unwrap_or_default()),
        Runtime::Missing | Runtime::Failed => Duration::ZERO,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_runtime_that_never_becomes_the_shell_is_not_waited_for() {
        let s = Duration::from_secs;
        assert_eq!(time_left(Runtime::Started, None), s(20));
        assert_eq!(time_left(Runtime::Running, Some(s(3))), s(17), "it is only starting");
        assert_eq!(time_left(Runtime::Running, Some(s(600))), Duration::ZERO, "Windows before December 2026");
        assert_eq!(time_left(Runtime::Missing, None) + time_left(Runtime::Failed, None), Duration::ZERO);
        assert_eq!(tenths(s(20)), 200);
    }

    #[test]
    fn this_process_has_just_started() {
        assert!(age(std::process::id()).is_some_and(|t| t < Duration::from_secs(3600)));
        assert!(age(0).is_none());
        assert!(session(std::process::id()).is_some());
    }
}
