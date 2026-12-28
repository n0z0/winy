//! The change to the account for lending. No program can sign somebody in, that is for Windows' own sign-in screen. When the account
//! is signed in already, Windows changes to it at once; else its sign-in screen comes up. The person's own session stays as it is
//! behind it, and Windows asks for the PIN or the finger before it opens again.
use super::*;
use windows_sys::Win32::System::RemoteDesktop::*;

const LOGON_UI: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Authentication\LogonUI";
const POLICY: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System";
const NOBODY: u32 = u32::MAX;

/// A policy, or the setting of the PC, takes away the change of accounts.
pub(super) fn forbidden() -> bool {
    i18n::reg::get_dword(POLICY, "HideFastUserSwitching") == Some(1)
}

fn user_of(session: u32) -> String {
    let (mut p, mut n) = (null_mut(), 0);
    unsafe {
        if WTSQuerySessionInformationW(null_mut(), session, WTSUserName, &mut p, &mut n) == 0 || p.is_null() {
            return String::new();
        }
        let len = (0..).take_while(|&i| *p.add(i) != 0).count();
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
        WTSFreeMemory(p.cast());
        s
    }
}

/// The session in which the account is signed in, on the screen or behind it.
fn signed_in() -> Option<u32> {
    let (mut p, mut n): (*mut WTS_SESSION_INFOW, u32) = (null_mut(), 0);
    unsafe {
        if WTSEnumerateSessionsW(null_mut(), 0, 1, &mut p, &mut n) == 0 {
            return None;
        }
        let ids: Vec<u32> = std::slice::from_raw_parts(p, n as usize).iter().map(|s| s.SessionId).collect();
        WTSFreeMemory(p.cast());
        ids.into_iter().find(|&id| id != 0 && user_of(id).eq_ignore_ascii_case(NAME))
    }
}

/// The sign-in screen starts with the account for lending. Windows writes these four itself at every sign-in, so nothing is left
/// to undo after the next one.
fn offer(sid: &str) {
    let pc = std::env::var("COMPUTERNAME").unwrap_or_default();
    for (name, value) in [("LastLoggedOnUser", format!(".\\{NAME}")), ("LastLoggedOnSAMUser", format!("{pc}\\{NAME}")), ("LastLoggedOnUserSID", sid.into()), ("SelectedUserSID", sid.into())] {
        soft("sign-in screen", run("reg", &["add", LOGON_UI, "/v", name, "/t", "REG_SZ", "/d", &value, "/f"]));
    }
}

/// What the sign-in screen starts with: `offer` changes the first four, Windows all of them.
const LAST: [&str; 6] = ["LastLoggedOnUser", "LastLoggedOnSAMUser", "LastLoggedOnUserSID", "SelectedUserSID", "LastLoggedOnDisplayName", "LastLoggedOnProvider"];

fn owner(sid: &str) -> Option<Vec<(&'static str, String)>> {
    let now: Vec<_> = LAST.into_iter().filter_map(|n| Some((n, i18n::reg::get_text(LOGON_UI, n)?))).collect();
    let known = now.iter().any(|(n, v)| *n == "LastLoggedOnUserSID" && !v.is_empty() && v != sid);
    known.then_some(now)
}

/// Waits for the borrower, then lets the sign-in screen start with the owner again, for the way back. Not longer than needed:
/// it also ends when somebody else has signed in, or nobody after a while.
fn then_offer_owner(before: Option<Vec<(&'static str, String)>>) {
    let start = std::time::Instant::now();
    loop {
        thread::sleep(std::time::Duration::from_secs(1));
        let (who, waited) = (user_of(unsafe { WTSGetActiveConsoleSessionId() }), start.elapsed().as_secs());
        if who.eq_ignore_ascii_case(NAME) {
            break;
        }
        // the change takes a moment: at first the owner is still there
        if waited > 900 || (waited > 20 && !who.is_empty()) {
            return;
        }
    }
    thread::sleep(std::time::Duration::from_secs(5)); // Windows writes the new account there itself
    for (name, value) in before.into_iter().flatten() {
        if !i18n::reg::set_text(LOGON_UI, name, &value) {
            log(&format!("lend: {name} was not put back"));
        }
    }
    soft("the way back", crate::task::run(BACK)); // signed in since before there was a button; a second one ends by itself
}

/// In the task that runs as SYSTEM: only that account may change to another session without its password.
pub(super) fn change(sid: &str) -> Result<String, String> {
    let screen = unsafe { WTSGetActiveConsoleSessionId() };
    if screen == NOBODY {
        return Err("nobody is at the PC".into());
    }
    let (there, before) = (signed_in(), owner(sid));
    if there == Some(screen) {
        return Ok(format!("{NAME} is at the PC already"));
    }
    if let Some(id) = there {
        if unsafe { WTSConnectSessionW(id, screen, wide("").as_ptr(), 0) } != 0 {
            log(&format!("lend: changed to {NAME}"));
            then_offer_owner(before);
            return Ok("the way back is ready".into());
        }
        log(&format!("lend: session {id} did not come up: {}", std::io::Error::last_os_error()));
    }
    offer(sid);
    if unsafe { WTSDisconnectSession(null_mut(), screen, 0) } == 0 {
        return Err(format!("the sign-in screen did not come up: {}", std::io::Error::last_os_error()));
    }
    log("lend: the sign-in screen is up");
    then_offer_owner(before);
    Ok("the way back is ready".into())
}
