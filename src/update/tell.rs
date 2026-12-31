//! Tells the signed-in user what a background update does: the phase goes to `update-progress.txt`, and the first one opens
//! the status window in the user's session. An update the user started has its own window, so nothing is opened for it.
use super::*;
use i18n::install::{Phase, now_secs, read_update_progress, write_update_progress};

static TOLD: AtomicBool = AtomicBool::new(false);
/// `autoupdate all`: the programs are started again when the update is in, and the bar has no window for it.
static ALL: AtomicBool = AtomicBool::new(false);
/// After a failure the hourly tries stay quiet about the same version for this long.
const QUIET: u64 = 24 * 3600;

/// "v0.8.16" of ".../download/v0.8.16/Winy.exe"; None for the manifest of the latest release.
pub(super) fn version_in(url: &str) -> Option<&str> {
    let v = url.split_once("/download/")?.1.split_once('/')?.0;
    ver(v).map(|_| v)
}

pub(super) fn tell(phase: Phase, version: &str, detail: &str) {
    let first = !TOLD.swap(true, Relaxed);
    // the old Winy.exe has opened the window for this version already (the new one goes on with it), or it failed not long ago
    let quiet = first && read_update_progress().is_some_and(|p| {
        p.version == version && (p.running(now_secs()) || p.phase == Phase::Failed && now_secs().saturating_sub(p.at) < QUIET)
    });
    write_update_progress(phase, version, detail);
    if first && ALL.load(Relaxed) {
        let _ = env::current_exe().map(|me| Command::new(me).arg("--update-status").spawn());
    } else if first && !quiet {
        open_status_window();
    }
}

/// The end, when this process has told of a beginning.
pub(super) fn tell_end(version: &str, outcome: &Result<String, String>) {
    if TOLD.load(Relaxed) {
        match outcome {
            Ok(_) => write_update_progress(if ALL.load(Relaxed) { Phase::Restart } else { Phase::Done }, version, ""),
            Err(e) => write_update_progress(Phase::Failed, version, &i18n::install::friendly_update_error(e)),
        }
    }
}

/// How long `autoupdate all` waits for an update that is running already.
const WAIT: u64 = 15 * 60;

/// `autoupdate all`, the click on the bar's mark: a newer release is put in and the programs that run an old version are started
/// again, at once and without a question. One that says no, because something in it is not saved, stays and is named in the window.
pub(crate) fn autoupdate_all() -> Result<String, String> {
    ALL.store(true, Relaxed);
    let end = now_secs() + WAIT;
    while now_secs() < end && read_update_progress().is_some_and(|p| p.running(now_secs())) {
        thread::sleep(std::time::Duration::from_secs(1));
    }
    let found = probe_latest();
    if let Ok(Some(v)) = &found {
        autoupdate(Some(v))?;
    }
    if !i18n::install::stale_components(&i18n::install::installed_components()).is_empty() {
        tell(Phase::Restart, &tracked_version(), "");
        // the installed copy: it may be newer than this one and know better what to start
        let r = Command::new(self_exe()).args(["autoupdate", "restart", "all"]).creation_flags(0x0800_0000).status();
        if !r.is_ok_and(|s| s.success()) {
            log("autoupdate all: not every program was started again");
        }
    }
    if TOLD.load(Relaxed) {
        write_update_progress(Phase::Done, &tracked_version(), "");
    }
    found.map(|_| String::new())
}
