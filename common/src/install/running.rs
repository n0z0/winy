//! What runs of the installed components, and since when.
use super::{component_exe_paths, installed_components, is_running_stale, matches_exe_or_old};
use std::{fs, path::{Path, PathBuf}};

pub(super) fn file_mtime_100ns(path: &Path) -> Option<u64> {
    use std::os::windows::fs::MetadataExt;
    fs::metadata(path).ok().map(|m| m.last_write_time())
}

/// When it started, `Some(None)` when that may not be read. None: it has ended, and stays in the list while somebody holds a handle.
pub(crate) fn running_since_100ns(pid: u32) -> Option<Option<u64>> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, FILETIME, STILL_ACTIVE},
        System::Threading::{GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    };
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return Some(None);
        }
        let mut code = STILL_ACTIVE as u32;
        GetExitCodeProcess(h, &mut code);
        let (mut created, mut exit, mut kern, mut user): (FILETIME, FILETIME, FILETIME, FILETIME) = std::mem::zeroed();
        let ok = GetProcessTimes(h, &mut created, &mut exit, &mut kern, &mut user) != 0;
        CloseHandle(h);
        (code == STILL_ACTIVE as u32).then_some(ok.then_some(((created.dwHighDateTime as u64) << 32) | (created.dwLowDateTime as u64)))
    }
}

/// Snapshot of running processes `(pid, lowercase_exe_path, created_100ns)`.
pub fn running_exe_snapshot() -> Vec<(u32, String, Option<u64>)> {
    crate::proc::list()
        .into_iter()
        .filter_map(|(pid, _)| {
            let p = crate::proc::exe_path(pid)?.to_lowercase();
            Some((pid, p, running_since_100ns(pid)?))
        })
        .collect()
}

/// Every running program of an installed component: (pid, its place today, start time in 100 ns since 1601, whether it is an old version).
pub fn running_programs() -> Vec<(u32, PathBuf, Option<u64>, bool)> {
    let procs = running_exe_snapshot();
    let mut out = vec![];
    for path in installed_components().iter().flat_map(|(id, _)| component_exe_paths(id)) {
        let target = path.to_string_lossy().to_lowercase();
        let mtime = file_mtime_100ns(&path);
        for (pid, p, created) in procs.iter().filter(|(_, p, _)| matches_exe_or_old(p, &target)) {
            out.push((*pid, path.clone(), *created, is_running_stale(p, &target, *created, mtime)));
        }
    }
    out
}
