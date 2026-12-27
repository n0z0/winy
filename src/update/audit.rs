//! `Winy.exe audit --json`: what is installed, what really runs, and whether updates are held back. Reads only. The field names
//! stay as they are once released: tools read them (docs/company.md).
use super::*;
use i18n::install::{ARP_KEY, installed_components, component_exe_paths, now_secs, read_update_state, running_programs, updates_required};
use report::{Facts, Program, json};

/// 100 ns since 1601 -> seconds since 1970.
fn unix(filetime: u64) -> u64 {
    (filetime / 10_000_000).saturating_sub(11_644_473_600)
}

pub(crate) fn audit() -> String {
    let home = home();
    let (last_check, latest, note) = read_update_state();
    let watch = held::Watch::read(&home);
    let versions = fs::read_to_string(home.join("versions.txt")).unwrap_or_default();
    let installed = i18n::install::installed_version();
    let deadline = held::Deadline::read(&home);
    let component = |exe: &Path| installed_components().iter().find(|(id, _)| component_exe_paths(id).iter().any(|p| p == exe)).map_or("", |c| c.0);
    let running = running_programs()
        .into_iter()
        .map(|(pid, exe, started, old)| {
            let started = started.map(unix);
            Program {
                program: exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                component: component(&exe),
                pid,
                session: session::of(pid),
                started,
                version: if old { started.and_then(|t| held::version_at(&versions, t)).map(str::to_string) } else { installed.clone() },
                old,
            }
        })
        .collect();
    json(&Facts {
        now: now_secs(),
        newer: latest.as_deref().zip(installed.as_deref()).is_some_and(|(l, i)| ver(l) > ver(i)),
        installed,
        latest,
        required: updates_required(),
        automatic: autoupdate_enabled(),
        asks_first: i18n::install::notify_only_enabled(),
        switched_off_by_hand: i18n::reg::get_dword(ARP_KEY, "AutoUpdate") == Some(0),
        task: crate::task::enabled(TASK),
        last_check,
        last_ok: (watch.ok > 0).then_some(watch.ok),
        failures: watch.failures,
        note,
        critical: deadline.map(|d| (d.version, d.due)),
        running,
        windows: super::privacy::windows(),
    })
}
