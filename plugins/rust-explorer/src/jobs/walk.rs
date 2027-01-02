use super::*;
use crate::exact as fs;
use std::{path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}}};
use crate::undo::UndoAction;

/// What a job posts back to the window as WM_JOB: the error (if any), an undo record for a finished file
/// operation, and whether a failed job already changed the disk (so older undo entries must be blocked).
/// `cut`: a cut that fully arrived, with its clipboard sequence number (the clipboard may be emptied now).
/// `since`: how far the undo history was when the job began; what came later did not go by it. `before`: what was selected then.
#[derive(Default)]
pub(crate) struct JobDone { pub err: Option<String>, pub undo: Option<UndoAction>, pub invalidate_undo: bool, pub cut: Option<u32>, pub since: u64, pub before: Vec<PathBuf> }

pub(crate) enum JobProduct { Undo(UndoAction), Moved(UndoAction, u32), Partial(UndoAction, String), Invalidate, Done(JobDone), None }

pub(super) struct JobError { pub(super) message: String, pub(super) invalidate_undo: bool }

impl From<String> for JobError {
    fn from(message: String) -> Self { Self { message, invalidate_undo: false } }
}

/// Puts a job in the list and makes its window. `at_once`: the caller waits for the end, so the window comes to the front now.
pub(super) fn begin(h: isize, order: Order, at_once: bool) -> Option<Arc<Progress>> {
    let p = Progress::of(order);
    running::add(&p);
    if !unsafe { crate::progress::show(&p, at_once) } {
        let why = std::io::Error::last_os_error();
        running::remove(&p);
        crate::warn(h as _, &why.to_string());
        return None; // never start a job that could wait for a missing dialog
    }
    Some(p)
}

pub(super) fn complete(p: &Progress, failed: bool) {
    let _ = p.end.set(End { cancelled: p.cancelled(), failed, last: snapshot_of(p, false) });
    running::remove(p);
    unsafe { crate::progress::job_ended(p); }
}

/// Runs a worker and posts its error and undo record back as WM_JOB.
pub(super) fn spawn(h: isize, order: Order, f: impl FnOnce(&Arc<Progress>) -> Result<JobProduct, JobError> + Send + 'static) -> bool {
    let before = if crate::desk() { vec![] } else { crate::selected().2 };
    let Some(p) = begin(h, order, false) else { return false };
    let ticker = std::thread::spawn({
        let p = p.clone();
        move || {
            // repaint the status line a few times a second while the job runs
            while p.end.get().is_none() {
                unsafe { crate::ui::status_dirty(h as _) };
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        }
    });
    std::thread::spawn(move || {
        background_io(); // the whole job (walking, copying, deleting) stays friendly to the UI and other apps
        let r = if running::turn(&p) { f(&p) } else { Ok(JobProduct::None) };
        // one that waited goes by what it waited for: together with this job, that cannot be taken back alone any more
        let since = if p.waited.load(Relaxed) { u64::MAX } else { p.since };
        let none = || JobDone { since, ..JobDone::default() };
        let done = match r {
            Ok(JobProduct::Undo(undo)) => JobDone { undo: Some(undo), ..none() },
            Ok(JobProduct::Moved(undo, seq)) => JobDone { undo: Some(undo), cut: Some(seq), ..none() },
            Ok(JobProduct::Partial(undo, err)) => JobDone { err: Some(err), undo: Some(undo), ..none() },
            Ok(JobProduct::Invalidate) => JobDone { invalidate_undo: true, ..none() },
            Ok(JobProduct::Done(done)) => JobDone { since, ..done },
            Ok(JobProduct::None) => none(),
            Err(e) => JobDone { err: Some(e.message), invalidate_undo: e.invalidate_undo, ..none() },
        };
        // the window of files is closed: said here, while the job still keeps the program alive
        if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsWindow(h as _) } == 0 {
            if let Some(e) = &done.err { crate::warn(std::ptr::null_mut(), e); }
        }
        complete(&p, done.err.is_some());
        // at once: a job that waited for this one must not be heard of before it
        let _ = crate::wm::JOB.post(h, JobDone { before, ..done });
        let _ = ticker.join();
    });
    true
}

// ---------- walking ----------

/// A file or folder to create: (source, path relative to the destination, size; None = folder).
pub(super) type Entry = (PathBuf, PathBuf, Option<u64>);

pub(crate) fn is_folder_link(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| std::os::windows::fs::FileTypeExt::is_symlink_dir(&m.file_type()))
}

/// The first junction or folder link directly inside `dir` (walk skips them: following could loop or copy a whole drive).
pub(super) fn folder_link_in(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| is_folder_link(p))
}

/// Everything under `src`, folders before their contents. Links and junctions to folders are not followed (no loops).
pub(super) fn walk(src: &Path, rel: PathBuf, out: &mut Vec<Entry>) -> std::io::Result<()> {
    walk_in(src, rel, out, None, Some(&mut vec![]))
}

/// Like `walk`, but stops early (returning no error) as soon as `stop` is set, so cancelling a huge tree is quick.
/// `left_out`: takes the folder links, which are not followed. None: they are listed as folders (never entered), so a delete
/// removes the link itself.
pub(super) fn walk_in(src: &Path, rel: PathBuf, out: &mut Vec<Entry>, stop: Option<&AtomicBool>, mut left_out: Option<&mut Vec<PathBuf>>) -> std::io::Result<()> {
    if stop.is_some_and(|s| s.load(Relaxed)) {
        return Ok(());
    }
    let md = fs::symlink_metadata(src)?;
    if left_out.is_none() && is_folder_link(src) {
        out.push((src.to_path_buf(), rel, None));
    } else if md.is_dir() {
        out.push((src.to_path_buf(), rel.clone(), None));
        for e in fs::read_dir(src)? {
            let e = e?;
            if stop.is_some_and(|s| s.load(Relaxed)) {
                break;
            }
            walk_in(&src.join(e.file_name()), rel.join(e.file_name()), out, stop, left_out.as_deref_mut())?;
        }
    } else if md.file_type().is_symlink() && fs::metadata(src).is_ok_and(|m| m.is_dir()) {
        if let Some(v) = left_out { v.push(src.to_path_buf()); } // skipped on purpose
    } else {
        out.push((src.to_path_buf(), rel, Some(fs::metadata(src).map_or(md.len(), |m| m.len()))));
    }
    Ok(())
}

/// `name`, or "name (2).ext", "name (3).ext"... the first that does not exist in `dir`.
pub fn free_name(dir: &Path, name: &str, is_dir: bool) -> PathBuf {
    free_name_beside(dir, name, is_dir, &mut std::collections::HashSet::new())
}

/// Like `free_name`, but also skips the names already handed out to this batch (`taken`, lowercased), so pasting two
/// sources from different folders that share a name never gives both the same destination.
pub(super) fn free_name_beside(dir: &Path, name: &str, is_dir: bool, taken: &mut std::collections::HashSet<String>) -> PathBuf {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !is_dir && !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    for n in 1.. {
        let candidate = if n == 1 { name.to_string() } else { format!("{stem} ({n}){ext}") };
        let key = candidate.to_lowercase();
        if !taken.contains(&key) {
            let p = dir.join(&candidate);
            if fs::symlink_metadata(&p).is_err() {
                taken.insert(key);
                return p;
            }
        }
    }
    unreachable!()
}

/// Whether `path` is `base` or lies under it, comparing components the way Windows does (case aside).
pub(super) fn path_inside(path: &Path, base: &Path) -> bool {
    let mut path = path.components();
    for b in base.components() {
        match path.next() {
            Some(p) if p.as_os_str().to_string_lossy().to_lowercase() == b.as_os_str().to_string_lossy().to_lowercase() => {}
            _ => return false,
        }
    }
    true
}

/// `paths` without those that lie inside another one of them: deleting the folder takes them along. A selection in search
/// results can hold both. The order stays; case is ignored, as in `path_inside`.
pub(super) fn outermost(paths: &[PathBuf]) -> Vec<PathBuf> {
    let key = |p: &PathBuf| PathBuf::from(p.to_string_lossy().to_lowercase());
    let all: std::collections::HashSet<PathBuf> = paths.iter().map(key).collect();
    paths.iter().filter(|p| !key(p).ancestors().skip(1).any(|a| all.contains(a))).cloned().collect()
}

/// Whether `to` is `src` or lies under it, comparing both lexical spellings and canonical targets (junctions, mapped
/// drives, UNC aliases, `\\?\` prefixes).
fn same_or_inside(to: &Path, src: &Path) -> bool {
    if path_inside(to, src) {
        return true;
    }
    fs::canonicalize(to)
        .ok()
        .zip(fs::canonicalize(src).ok())
        .is_some_and(|(to_c, src_c)| path_inside(&to_c, &src_c))
}

/// Plain paths on a drive (not shell items like a phone or a library), and the destination not inside a source.
pub fn can_fast_copy(from: &[PathBuf], to: &Path) -> bool {
    fs::is_dir(to) && to.has_root() && !from.is_empty() && from.iter().all(|p| p.has_root() && fs::symlink_metadata(p).is_ok() && !same_or_inside(to, p))
}

/// `p` is the very item sitting at `dst` (same folder, maybe spelled differently: clipboard and address bar can differ).
pub(crate) fn is_itself(p: &Path, dst: &Path) -> bool {
    fs::canonicalize(p).ok().zip(fs::canonicalize(dst).ok()).is_some_and(|(a, b)| a.as_os_str().eq_ignore_ascii_case(b.as_os_str()))
}

/// Some source's name is already taken in `to` by another item. Copying a file into the folder it sits in is no clash:
/// our copier gives the new file " (2)" (Explorer's " - Copy"), while the shell refuses with "source and destination names
/// are the same". A file from elsewhere with a taken name still goes to the shell, which asks what to do (#433).
pub fn clashes(from: &[PathBuf], to: &Path) -> bool {
    from.iter().any(|p| {
        let Some(name) = p.file_name() else { return false };
        let dst = to.join(name);
        fs::symlink_metadata(&dst).is_ok() && !is_itself(p, &dst)
    })
}

/// The destination accepts new files without elevation (otherwise the shell copy asks for it).
pub fn writable(dir: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_DELETE_ON_CLOSE;
    static TRY: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); // jobs ask for the same folder at the same time
    let t = dir.join(format!(".winy-{}-{}.tmp", std::process::id(), TRY.fetch_add(1, Relaxed)));
    fs::OpenOptions::new().write(true).create_new(true).share_mode(0).custom_flags(FILE_FLAG_DELETE_ON_CLOSE).open(fs::exact(&t)).is_ok()
}

/// It may be taken away without an administrator. That is asked of the item itself: in C:\ a person may make no files, and yet move
/// a folder of their own.
pub fn may_go(p: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::{Foundation::ERROR_ACCESS_DENIED, Storage::FileSystem::{DELETE, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT}};
    let it = fs::OpenOptions::new().access_mode(DELETE).share_mode(7).custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).open(fs::exact(p));
    !it.is_err_and(|e| e.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32)) // one that is in use is asked about later
}

/// Same volume: a move is a rename there, the shell does that instantly.
pub fn same_volume(a: &Path, b: &Path) -> bool {
    let root = |p: &Path| p.components().next().map(|c| c.as_os_str().to_string_lossy().to_lowercase());
    root(a).is_some() && root(a) == root(b)
}
