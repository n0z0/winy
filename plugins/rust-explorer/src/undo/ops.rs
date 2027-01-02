use crate::*;
use crate::exact as fs;
use super::{HistoryEvent, UndoAction, record, record_unsupported};

pub(crate) fn shell_paste(h: HWND, cut: bool, paths: &[PathBuf], dir: &Path) -> bool {
    let clash = dir.starts_with(sh::PORTABLE) || jobs::clashes(paths, dir);
    let selected;
    let paths = if !cut && clash && dir.is_absolute() {
        if let Some(taken) = copy_conflicts::local(paths, dir) {
            match copy_conflicts::prompt(h, paths, dir, &taken) {
                Ok(Some(keep)) if !keep.is_empty() => {
                    selected = keep.into_iter().map(|i| paths[i].clone()).collect::<Vec<_>>();
                    // Windows may rename or skip a late collision. Keep the original batch's conservative Undo behavior.
                    &selected[..]
                }
                Ok(_) => return false,
                Err(e) => { warn(h, &e); return false; }
            }
        } else { paths } // a mixed tree or unknown metadata: keep Windows' original conflict/recovery UI
    } else { paths };
    let plan: Vec<(PathBuf, PathBuf)> = if clash {
        Vec::new()
    } else {
        paths.iter().filter_map(|p| p.file_name().map(|n| (p.clone(), dir.join(n)))).collect()
    };
    let outcome = sh::fileop(h, if cut { sh::Op::Move } else { sh::Op::Copy }, paths, &dir.to_path_buf());
    let done = matches!(outcome, sh::Outcome::Done);
    match outcome {
        sh::Outcome::Done => {
            if plan.len() == paths.len() && plan.iter().all(|(src, dst)| !pins::same_path(src, dst) && fs::symlink_metadata(dst).is_ok()) {
                if cut { record(UndoAction::Move(plan)); }
                else { record(UndoAction::Copy(plan)); }
            } else {
                record_unsupported();
            }
        }
        sh::Outcome::Cancelled => {} // the user cancelled the shell prompt: nothing happened, nothing to record
        sh::Outcome::Failed(_) => {
            // The shell reports its own failure, but it may have completed part of the batch before failing.
            if plan.iter().any(|(src, dst)| fs::symlink_metadata(dst).is_ok() || (cut && fs::symlink_metadata(src).is_err())) {
                record_unsupported();
            }
        }
    }
    done
}

/// Delete to the Recycle Bin through the shell. The progress sink reports the recycle-bin items created by this
/// operation, so there is no full "scan every drive before and after" on the UI thread.
/// true = all of it was deleted; false = the shell failed or the user cancelled. Blocks: only for a drop, which has to
/// tell its source what happened; everything else uses `delete_in_background`.
pub(crate) fn delete_to_bin(h: HWND, paths: &[PathBuf], _dir: &Path) -> bool {
    // it would have to wait for that job, and this window with it
    if jobs::in_use(&jobs::Touches::delete(paths)) { super::run::warn_busy(h); return false; }
    let Some(asked) = ask_delete::confirm(h, paths) else { return false };
    let (done, history) = recycle_paths(h, paths, asked);
    match history {
        Some(HistoryEvent::Action(action)) => record(action),
        Some(HistoryEvent::Unsupported(since)) => super::record_unsupported_since(since),
        None => {}
    }
    done
}

/// Return the actual result to the drag source while retaining partial successes for Undo.
fn recycle_paths(h: HWND, paths: &[PathBuf], asked: bool) -> (bool, Option<HistoryEvent>) {
    let r = jobs::recycle_modal(h as isize, paths, asked);
    if let sh::Outcome::Failed(e) = &r.outcome { warn(h, e); }
    let history = if !r.fresh.is_empty() {
        Some(HistoryEvent::Action(UndoAction::Recycle(r.fresh)))
    } else if !r.deleted.is_empty() || (matches!(r.outcome, sh::Outcome::Done) && paths.iter().any(|p| fs::symlink_metadata(p).is_err())) {
        Some(HistoryEvent::Unsupported(super::so_far())) // went somewhere we cannot put back (a phone, a permanent delete)
    } else {
        None
    };
    (matches!(r.outcome, sh::Outcome::Done), history)
}

/// Delete to the Recycle Bin on a background thread with the progress dialog: pause, resume and cancel reach the
/// shell through the operation's progress sink; WM_JOB records the undo and reloads.
pub(crate) fn delete_in_background(h: HWND, paths: &[PathBuf]) {
    let Some(asked) = ask_delete::confirm(h, paths) else { return };
    jobs::recycle_delete(h as isize, paths.to_vec(), asked);
}

