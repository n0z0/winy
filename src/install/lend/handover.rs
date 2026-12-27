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

/// In the task that runs as SYSTEM: only that account may change to another session without its password.
pub(super) fn change(sid: &str) -> Result<String, String> {
    let screen = unsafe { WTSGetActiveConsoleSessionId() };
    if screen == NOBODY {
        return Err("nobody is at the PC".into());
    }
    let there = signed_in();
    if there == Some(screen) {
        return Ok(format!("{NAME} is at the PC already"));
    }
    if let Some(id) = there {
        if unsafe { WTSConnectSessionW(id, screen, wide("").as_ptr(), 0) } != 0 {
            return Ok(format!("changed to {NAME}"));
        }
        log(&format!("lend: session {id} did not come up: {}", std::io::Error::last_os_error()));
    }
    offer(sid);
    if unsafe { WTSDisconnectSession(null_mut(), screen, 0) } == 0 {
        return Err(format!("the sign-in screen did not come up: {}", std::io::Error::last_os_error()));
    }
    Ok("the sign-in screen is up".into())
}
