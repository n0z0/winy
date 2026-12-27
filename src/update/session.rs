//! The desktops of the people who are signed in, seen from the hourly task (SYSTEM).
use super::*;
use windows_sys::Win32::{
    Security::{DuplicateTokenEx, SecurityImpersonation, SetTokenInformation, TOKEN_ALL_ACCESS, TokenPrimary, TokenSessionId},
    System::{
        Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock},
        RemoteDesktop::{ProcessIdToSessionId, WTS_SESSION_INFOW, WTSEnumerateSessionsW, WTSFreeMemory, WTSQueryUserToken, WTSSendMessageW},
        Threading::{CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateProcessAsUserW, GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_INFORMATION, STARTUPINFOW, WaitForSingleObject},
    },
};

pub(super) fn of(pid: u32) -> u32 {
    let mut id = u32::MAX;
    unsafe { ProcessIdToSessionId(pid, &mut id) };
    id
}

fn user_token(id: u32) -> Option<HANDLE> {
    let mut t: HANDLE = null_mut();
    (unsafe { WTSQueryUserToken(id, &mut t) } != 0).then_some(t)
}

/// Every session with somebody in it, also one that another person has switched away from.
pub(super) fn signed_in() -> Vec<u32> {
    let (mut p, mut n): (*mut WTS_SESSION_INFOW, u32) = (null_mut(), 0);
    unsafe {
        if WTSEnumerateSessionsW(null_mut(), 0, 1, &mut p, &mut n) == 0 {
            return vec![];
        }
        let ids: Vec<u32> = std::slice::from_raw_parts(p, n as usize).iter().map(|s| s.SessionId).collect();
        WTSFreeMemory(p.cast());
        ids.into_iter().filter(|&id| id != 0 && user_token(id).map(|t| CloseHandle(t)).is_some()).collect()
    }
}

/// A plain message box of Windows on that desktop. It needs no program of ours there, so a standard account sees it too.
pub(super) fn message(id: u32, title: &str, text: &str) {
    let (t, x) = (wide(title), wide(text));
    let mut answer = 0;
    let bytes = |v: &[u16]| (v.len() as u32 - 1) * 2;
    unsafe { WTSSendMessageW(null_mut(), id, t.as_ptr(), bytes(&t), x.as_ptr(), bytes(&x), MB_OK | MB_ICONWARNING, 0, &mut answer, 0) };
}

/// Starts `exe args` in session `id` with the rights of this process and waits for it, three minutes at most.
pub(super) fn run_as_system(id: u32, exe: &Path, args: &str) {
    unsafe {
        let (mut own, mut t): (HANDLE, HANDLE) = (null_mut(), null_mut());
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ALL_ACCESS, &mut own) == 0 {
            return;
        }
        if DuplicateTokenEx(own, TOKEN_ALL_ACCESS, null(), SecurityImpersonation, TokenPrimary, &mut t) != 0 {
            if SetTokenInformation(t, TokenSessionId, (&id as *const u32).cast(), 4) != 0 {
                if let Some(p) = start(t, exe, args, null()) {
                    WaitForSingleObject(p, 180_000);
                    CloseHandle(p);
                }
            }
            CloseHandle(t);
        }
        CloseHandle(own);
    }
}

/// Starts `exe args` as the person of this session, with that person's folders.
pub(super) fn run_as_user(exe: &Path, args: &str) {
    let Some(t) = user_token(of(std::process::id())) else { return };
    unsafe {
        let mut env = null_mut();
        let has = CreateEnvironmentBlock(&mut env, t, 0) != 0;
        if let Some(p) = start(t, exe, args, if has { env } else { null() }) {
            CloseHandle(p);
        }
        if has {
            DestroyEnvironmentBlock(env);
        }
        CloseHandle(t);
    }
}

unsafe fn start(token: HANDLE, exe: &Path, args: &str, env: *const core::ffi::c_void) -> Option<HANDLE> {
    let mut cmd = wide(&format!("\"{}\" {args}", exe.display()));
    let desktop = wide(r"winsta0\default");
    let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: desktop.as_ptr() as *mut u16, ..zeroed() };
    let mut pi: PROCESS_INFORMATION = zeroed();
    let flags = CREATE_NO_WINDOW | if env.is_null() { 0 } else { CREATE_UNICODE_ENVIRONMENT };
    if CreateProcessAsUserW(token, null(), cmd.as_mut_ptr(), null(), null(), 0, flags, env, null(), &si, &mut pi) == 0 {
        return None;
    }
    CloseHandle(pi.hThread);
    Some(pi.hProcess)
}

unsafe extern "system" fn collect(h: HWND, to: LPARAM) -> i32 {
    let (pid, list) = &mut *(to as *mut (u32, Vec<HWND>));
    let mut p = 0;
    GetWindowThreadProcessId(h, &mut p);
    if p == *pid {
        list.push(h);
    }
    1
}

/// Asks a program as Windows does before a sign-out: may you be closed? True when every window of it says yes; it has then put
/// its work away and has ended, or may be ended. A window that does not answer counts as a no.
pub(super) fn agrees(pid: u32) -> bool {
    const CLOSEAPP: LPARAM = 1; // ENDSESSION_CLOSEAPP: only this program, not the whole session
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

const SYNCHRONIZE: u32 = 0x0010_0000;
