use super::*;

/// A newer signed release than this one, found by the installer window (None until found, or when up to date).
pub(crate) static NEWER: Mutex<Option<String>> = Mutex::new(None);
/// The check went through and found nothing newer: the window says so instead of saying nothing.
pub(crate) static CHECKED_OK: AtomicBool = AtomicBool::new(false);

/// This build's version. Not the installed one: an old Winy.exe then called itself new and hid the update (#311).
pub(crate) fn current() -> &'static str {
    concat!("v", env!("CARGO_PKG_VERSION"))
}

/// Asks GitHub for the latest signed manifest (only to compare versions, nothing is installed); remembers a newer one in `NEWER`.
pub(crate) fn look_for_update() -> Option<String> {
    let answer = probe();
    CHECKED_OK.store(matches!(answer, Ok(None)), Relaxed);
    let r = answer.ok().flatten();
    *NEWER.lock().unwrap() = r.clone();
    r
}

pub(super) fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Checks real internet reachability through Windows' documented `INetworkListManager` COM API.
pub(crate) fn internet_online() -> bool {
    use windows::Win32::Networking::NetworkListManager::{INetworkListManager, NLM_CONNECTIVITY_IPV4_INTERNET, NLM_CONNECTIVITY_IPV6_INTERNET, NetworkListManager};
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(nlm) = CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL) else {
            return false;
        };
        let Ok(c) = nlm.GetConnectivity() else {
            return false;
        };
        (c.0 & (NLM_CONNECTIVITY_IPV4_INTERNET.0 | NLM_CONNECTIVITY_IPV6_INTERNET.0)) != 0
    }
}

pub(super) fn save_state(latest: Option<&str>, note: &str) {
    let _ = i18n::install::write_update_state(now_secs(), latest, note);
}


/// One background check (`Winy.exe autoupdate watch`, started every hour by the Winy-update task): no window, no tray icon.
/// Up to 0.8.8 this was a loop that never ended; the name stays because installed tasks call it.
pub(crate) fn autoupdate_watch() -> Result<String, String> {
    let r = look_after();
    // last: it waits for an answer
    if lend::question_due() && tell_user("--ask-office") {
        lend::offered();
    }
    r
}

fn look_after() -> Result<String, String> {
    held::note_version(&home());
    super::privacy::keep();
    lend::keep_closed();
    crate::install::edge::keep_away();
    if !autoupdate_enabled() {
        // switched off, perhaps in the registry and not by us: said once
        if !held::Watch::read(&home()).off_told {
            event(Event::UpdatesOff, "Automatic updates are switched off");
            told_off(true);
        }
        return Ok(String::new());
    }
    told_off(false);
    let r = watch_once();
    i18n::tweaks::drop_old_chrome_policies();
    super::leftover::finish_removing_apps(); // after the update, which may have brought a better purge.exe; needs no internet
    r
}

fn watch_once() -> Result<String, String> {
    if !internet_online() {
        return Ok("autoupdate watch: offline".into()); // the task only knows that some network is up
    }
    if i18n::install::notify_only_enabled() {
        let found = probe_latest().inspect_err(|e| log(&format!("autoupdate watch: {e}")));
        checked(&found);
        if let Some(v) = found? {
            remind(&v, Some(schedule::AGAIN));
        }
        return Ok(String::new());
    }
    // Default matches upstream behavior: silent background apply when Auto-update is on.
    let before = tracked_version();
    let r = autoupdate(None);
    checked(&r);
    held::note_version(&home());
    if r.is_ok() && tracked_version() != before {
        event(Event::Updated, &format!("Winy was updated from {before} to {}", tracked_version()));
    }
    super::refresh::after_update();
    if r.is_ok() {
        remind(&tracked_version(), None); // once per version: which one is installed now, and what still has to be restarted
    }
    r
}

/// How the check ended goes to held.rs, and to the event log when it keeps failing.
fn checked<T>(r: &Result<T, String>) {
    let mut w = held::Watch::read(&home());
    let tell = w.ended(r.is_ok(), now_secs());
    w.write(&home());
    if let (true, Err(e)) = (tell, r) {
        event(Event::Failing, &format!("The check for updates failed {} times in a row. Installed: {}. Last error: {e}", w.failures, tracked_version()));
    }
    if let Err(e) = r {
        let cause = i18n::install::cause(e);
        if w.tell_person(cause != i18n::install::Cause::Unknown) && tell_user(&format!("--update-stuck {}", i18n::install::cause_word(cause))) {
            w.stuck_told = true; // one that nobody could see is tried again next hour
            w.write(&home());
        }
    }
}

fn notified_file() -> PathBuf {
    home().join("notified.txt")
}

pub(crate) fn mark_notified(version: &str) {
    let _ = fs::write(notified_file(), version);
}

/// Shows the popup when it is due. One that nobody could see (a game in front, nobody signed in) is tried again next hour.
fn remind(version: &str, again: Option<std::time::Duration>) {
    let text = fs::read_to_string(notified_file()).ok();
    let age = fs::metadata(notified_file()).and_then(|m| m.modified()).ok().map(|t| t.elapsed().unwrap_or_default());
    if schedule::due(text.as_deref().zip(age), version, again) && notify_user_update(version) {
        mark_notified(version);
    }
}

/// Launches the fullscreen-safe update popup (`Winy Updater.exe --notify <ver>`).
/// From an interactive session it checks `is_fullscreen_or_busy()` first; from Session 0 (SYSTEM)
/// it launches into the active console user's session so the popup itself checks fullscreen state there.
/// False when nobody saw it.
pub(crate) fn notify_user_update(version: &str) -> bool {
    tell_user(&format!("--notify {version}"))
}

/// Shows a notice of notify_ui on the desktop of whoever is signed in. False when nobody saw it.
fn tell_user(args: &str) -> bool {
    let exe = notify_exe();
    if !exe.is_file() {
        return false;
    }
    if !in_service_session() {
        return !i18n::install::is_fullscreen_or_busy() && Command::new(exe).args(args.split(' ')).creation_flags(0x0800_0000).spawn().is_ok();
    }
    // Session 0 (SYSTEM watcher): launch inside the active console user's session.
    spawn_in_console_session(&exe, args, true)
}

fn notify_exe() -> PathBuf {
    let (own, updater) = (self_exe(), i18n::install::updater_exe());
    if updater.is_file() && !(i18n::install::settings_installed() && own.is_file()) { updater } else { own }
}

/// Session 0: the hourly task, which has no desktop of its own.
pub(super) fn in_service_session() -> bool {
    use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    let mut session = u32::MAX;
    unsafe { ProcessIdToSessionId(std::process::id(), &mut session) != 0 && session == 0 }
}

/// The window that follows a background update. It is not waited for: it stays until the update is over.
pub(super) fn open_status_window() {
    let exe = env::current_exe().unwrap_or_else(|_| notify_exe());
    if in_service_session() && spawn_in_console_session(&exe, "--update-status", false) {
        log("autoupdate: the status window is shown");
    }
}

/// Exit code of `--notify` when a fullscreen program kept the popup away.
pub(crate) const NOTIFY_SUPPRESSED: u32 = 3;

/// Starts `exe args` on the desktop of the signed-in user. `wait`: until it ends; false when it says nobody could see it.
fn spawn_in_console_session(exe: &Path, args: &str, wait: bool) -> bool {
    use windows_sys::Win32::{
        Security::{DuplicateTokenEx, GetTokenInformation, SecurityImpersonation, TOKEN_ALL_ACCESS, TokenLinkedToken, TokenPrimary},
        System::{
            RemoteDesktop::{WTSGetActiveConsoleSessionId, WTSQueryUserToken},
            Threading::{CREATE_NO_WINDOW, CreateProcessAsUserW, GetExitCodeProcess, PROCESS_INFORMATION, STARTUPINFOW, WaitForSingleObject},
        },
    };
    unsafe {
        let sid = WTSGetActiveConsoleSessionId();
        if sid == u32::MAX {
            return false;
        }
        let mut user_tok: HANDLE = null_mut();
        if WTSQueryUserToken(sid, &mut user_tok) == 0 {
            return false;
        }
        // Prefer linked elevated token so a requireAdministrator exe can open inside the user's session without error 740.
        let mut linked: HANDLE = null_mut();
        let mut ret = 0u32;
        let use_tok = if GetTokenInformation(user_tok, TokenLinkedToken, (&mut linked as *mut HANDLE).cast(), size_of::<HANDLE>() as u32, &mut ret) != 0 && !linked.is_null() {
            linked
        } else {
            user_tok
        };
        let mut prim: HANDLE = null_mut();
        let dup = DuplicateTokenEx(use_tok, TOKEN_ALL_ACCESS, null(), SecurityImpersonation, TokenPrimary, &mut prim) != 0;
        if !linked.is_null() {
            CloseHandle(linked);
        }
        CloseHandle(user_tok);
        if !dup {
            return false;
        }
        let mut cmd = wide(&format!("\"{}\" {args}", exe.display()));
        let mut si: STARTUPINFOW = zeroed();
        si.cb = size_of::<STARTUPINFOW>() as u32;
        let desktop = wide(r"winsta0\default");
        si.lpDesktop = desktop.as_ptr() as *mut u16;
        let mut pi: PROCESS_INFORMATION = zeroed();
        let started = CreateProcessAsUserW(prim, null(), cmd.as_mut_ptr(), null(), null(), 0, CREATE_NO_WINDOW, null(), null(), &si, &mut pi) != 0;
        CloseHandle(prim);
        if !started {
            return false;
        }
        let mut code = 0;
        if wait {
            WaitForSingleObject(pi.hProcess, 180_000); // it closes itself after two minutes at most
            GetExitCodeProcess(pi.hProcess, &mut code);
        }
        CloseHandle(pi.hProcess);
        CloseHandle(pi.hThread);
        code != NOTIFY_SUPPRESSED
    }
}
