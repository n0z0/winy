//! Before a program is started again after an update: it is asked first, and it comes back with what it had open.
use crate::proc;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM, WPARAM},
    System::Threading::{OpenProcess, WaitForSingleObject},
    UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindow, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_ENDSESSION, WM_QUERYENDSESSION},
};

/// What follows the program in its command line.
pub fn arguments(cmdline: &str) -> &str {
    let s = cmdline.trim_start();
    match s.strip_prefix('"') {
        Some(rest) => rest.split_once('"').map_or("", |(_, a)| a),
        None => s.split_once(' ').map_or("", |(_, a)| a),
    }
    .trim()
}

/// The arguments a running program was started with. Empty when they cannot be read.
pub fn arguments_of(pid: u32) -> String {
    proc::cmdline(pid).map(|c| arguments(&c).to_string()).unwrap_or_default()
}

/// A window with somebody's work in it, not the bar, the search or the desktop, which are started again without asking.
pub fn has_work(exe: &str, args: &str) -> bool {
    !matches!(exe, "topbar.exe" | "reshell.exe" | "winy-launcher.exe" | "winy-search.exe" | "winy-shell.exe") && args.split(' ').next() != Some("--desktop")
}

/// Whether it can be opened again just like that. wintools.exe is twelve programs in one: without a name it only shows its help.
pub fn opens_again(exe: &str, args: &str) -> bool {
    exe != "wintools.exe" || !matches!(args.split(' ').next(), None | Some("" | "notify"))
}

unsafe extern "system" fn collect(h: HWND, to: LPARAM) -> i32 {
    unsafe {
        let (pid, list) = &mut *(to as *mut (u32, Vec<HWND>));
        let mut p = 0;
        GetWindowThreadProcessId(h, &mut p);
        if p == *pid {
            list.push(h);
        }
    }
    1
}

/// Asks a program as Windows does before a sign-out: may you be closed? True when every window of it says yes; it has then put
/// its work away and has ended, or may be ended. A window that does not answer counts as a no.
pub fn agrees(pid: u32) -> bool {
    const CLOSEAPP: LPARAM = 1; // ENDSESSION_CLOSEAPP: only this program, not the whole session
    const SYNCHRONIZE: u32 = 0x0010_0000;
    let mut found: (u32, Vec<HWND>) = (pid, vec![]);
    unsafe {
        EnumWindows(Some(collect), &mut found as *mut _ as LPARAM);
        let say = |h: HWND, msg: u32, wp: WPARAM| {
            let mut r = 0usize;
            (SendMessageTimeoutW(h, msg, wp, CLOSEAPP, SMTO_ABORTIFHUNG, 5000, &mut r) != 0).then_some(r)
        };
        let yes = found.1.iter().all(|&h| say(h, WM_QUERYENDSESSION, 0).is_some_and(|r| r != 0) || IsWindow(h) == 0);
        for &h in &found.1 {
            say(h, WM_ENDSESSION, yes as WPARAM);
        }
        if yes {
            let p = OpenProcess(SYNCHRONIZE, 0, pid);
            if !p.is_null() {
                WaitForSingleObject(p, 1500);
                CloseHandle(p);
            }
        }
        yes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_come_after_a_quoted_or_a_plain_program() {
        assert_eq!(arguments(r#""C:\Program Files\wintools\wintools.exe" notepad "C:\a b.txt""#), r#"notepad "C:\a b.txt""#);
        assert_eq!(arguments(r"C:\x\topbar.exe --a  b"), "--a  b");
        assert_eq!((arguments(r#""C:\x.exe""#), arguments("x.exe"), arguments("")), ("", "", ""));
    }

    #[test]
    fn only_windows_with_work_are_asked() {
        assert!(has_work("wintools.exe", "paint") && has_work("winy-explorer.exe", r"C:\Users"));
        assert!(!has_work("topbar.exe", "") && !has_work("winy-explorer.exe", "--desktop"));
    }

    #[test]
    fn wintools_is_never_opened_without_the_name_of_a_tool() {
        assert!(opens_again("wintools.exe", "notepad a.txt") && opens_again("winy-drop.exe", ""));
        assert!(!opens_again("wintools.exe", "") && !opens_again("wintools.exe", "notify a b"));
    }
}
