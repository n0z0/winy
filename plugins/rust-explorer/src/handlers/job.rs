//! A file job has ended (WM_JOB).
use super::*;

pub(crate) fn job_done(h: HWND, done: jobs::JobDone) {
    let (new, unpacked): (Vec<PathBuf>, bool) = match &done.undo {
        Some(UndoAction::Unpacked(new)) => (new.clone(), true),
        Some(UndoAction::Copy(pairs) | UndoAction::Move(pairs)) => (pairs.iter().map(|p| p.1.clone()).collect(), false),
        _ => (vec![], false),
    };
    if done.invalidate_undo { record_unsupported(); }
    else if let Some(undo) = done.undo { record(undo); }
    let kept = refresh(h); // the person may have gone on to other files while it ran
    if unpacked { show_unpacked(h, &new, kept); } else if !kept { select_new(&new); }
    unsafe { ui::status_dirty(h) };
    if let Some(e) = done.err { warn(h, &e); }
    if let Some(clipboard) = done.cut { cut_arrived(clipboard); }
    if let Some(jobs::Again { from, to, cut }) = done.again {
        let new: Vec<PathBuf> = from.iter().filter_map(|p| p.file_name()).map(|n| to.join(n)).collect();
        if bring(h, from, &to, cut) == Brought::Done && !refresh(h) { select_new(&new); }
    }
}
