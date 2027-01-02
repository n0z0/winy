//! A paste that had to wait, when only the shell can do it: a move on one drive, a name that was taken meanwhile, a folder that asks
//! for an administrator. It is done inside the job, which so keeps its turn until the files are where they belong. Handed back to the
//! window instead, a delete that waits for this job would have taken them away first.
use super::{Progress, background_io_ends, walk::{JobDone, JobError, JobProduct}};
use crate::{actions::still_there, sh, undo::UndoAction};
use std::path::{Path, PathBuf};
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows_sys::Win32::UI::WindowsAndMessaging::IsWindow;

pub(super) fn bring(h: isize, from: &[PathBuf], to: &Path, cut: Option<u32>, p: &Progress) -> Result<JobProduct, JobError> {
    still_there(vec![to.to_path_buf()]).1.map_or(Ok(()), Err)?;
    let (from, gone) = still_there(from.to_vec());
    if from.is_empty() { return Err(gone.unwrap_or_default().into()); }
    let plan: Vec<(PathBuf, PathBuf)> = if super::clashes(&from, to) { vec![] } else {
        from.iter().filter_map(|p| p.file_name().map(|n| (p.clone(), to.join(n)))).collect()
    };
    if !p.wait() { return Ok(JobProduct::None); }
    unsafe { crate::progress::hand_over(p) }; // the shell shows its own, with a Cancel button that works
    background_io_ends();
    unsafe { OleInitialize(None) }.map_err(|e| e.to_string())?;
    let owner = if unsafe { IsWindow(h as _) } != 0 { h } else { 0 }; // for the questions of the shell
    let outcome = sh::fileop(owner as _, if cut.is_some() { sh::Op::Move } else { sh::Op::Copy }, &from, &to.to_path_buf());
    unsafe { OleUninitialize() };
    let there = |p: &Path| crate::exact::symlink_metadata(p).is_ok();
    let changed = || plan.is_empty() || plan.iter().any(|(src, dst)| there(dst) || !there(src));
    match outcome {
        sh::Outcome::Cancelled => { p.stop(); Ok(if changed() { JobProduct::Invalidate } else { JobProduct::None }) }
        sh::Outcome::Failed(message) => Err(JobError { message, invalidate_undo: changed() }),
        sh::Outcome::Done => {
            let known = plan.len() == from.len() && plan.iter().all(|(src, dst)| !crate::pins::same_path(src, dst) && there(dst));
            let undo = known.then(|| if cut.is_some() { UndoAction::Move(plan) } else { UndoAction::Copy(plan) });
            Ok(JobProduct::Done(JobDone { invalidate_undo: undo.is_none(), undo, cut, err: gone, ..JobDone::default() }))
        }
    }
}
