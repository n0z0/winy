//! The jobs at work, in the order they were asked for. They run at the same time; one that uses the files of an earlier one
//! waits for it, and its progress window says so.
use super::{Choice, Order, Progress, shown_files, touch::Touches};
use std::{path::Path, sync::{Arc, Mutex, MutexGuard, atomic::Ordering::Relaxed}, time::Duration};
use winy_common::{t, tf};
use crate::size_text;

static JOBS: Mutex<Vec<Arc<Progress>>> = Mutex::new(Vec::new());

fn all() -> MutexGuard<'static, Vec<Arc<Progress>>> { JOBS.lock().unwrap_or_else(|e| e.into_inner()) }

pub(super) fn add(p: &Arc<Progress>) { all().push(p.clone()); }

pub(super) fn remove(p: &Progress) { all().retain(|j| !std::ptr::eq(Arc::as_ptr(j), p)); }

pub fn busy() -> bool { !all().is_empty() }

/// A job changes something in `dir`: its rows are read again when it ends, not at every file.
pub fn changes(dir: &Path) -> bool {
    let jobs = all().clone(); // the disk is asked below, and a job must not wait for that
    jobs.iter().any(|j| j.touches.changes(dir))
}

/// Something that moves files with a window of the shell's own: the others take turns with it as with a job. Ends when it is dropped.
pub struct Listed(Arc<Progress>);

impl Listed {
    pub fn new(what: String, touches: Touches, cut: Option<u32>) -> Listed {
        let p = Progress::of(Order { what, touches, cut });
        add(&p);
        Listed(p)
    }

    pub fn since(&self) -> u64 { self.0.since }
}

impl Drop for Listed {
    fn drop(&mut self) { super::walk::complete(&self.0, false); }
}

/// A job uses a file that lies `there` (on a drive that is to be taken out).
pub fn uses(there: impl Fn(&Path) -> bool) -> bool { all().iter().any(|j| j.touches.any(&there)) }

/// What uses `t` would have to wait for a job.
pub fn in_use(t: &Touches) -> bool { all().iter().any(|j| j.touches.meets(t)) }

/// The files that were cut with this clipboard number are on their way.
pub fn moves(clipboard: u32) -> bool { clipboard != 0 && all().iter().any(|j| j.cut == Some(clipboard)) }

/// Waits until no earlier job uses the files of `p`. False: cancelled before that, and nothing was touched.
pub(super) fn turn(p: &Arc<Progress>) -> bool {
    // the later ones wait for this one, so none waits for itself
    let before: Vec<_> = all().iter().take_while(|j| !Arc::ptr_eq(j, p)).filter(|j| j.touches.meets(&p.touches)).cloned().collect();
    for job in &before {
        while job.end.get().is_none() {
            *p.held.lock().unwrap_or_else(|e| e.into_inner()) = Some(job.what.clone());
            if p.cancelled() { break; }
            std::thread::sleep(Duration::from_millis(40));
        }
    }
    *p.held.lock().unwrap_or_else(|e| e.into_inner()) = None;
    if !before.is_empty() { p.begins_now(); }
    p.wait()
}

/// Esc in the list: the job that was started last (of those that listen: the shell has a Cancel button of its own).
pub fn cancel_last() { if let Some(p) = all().iter().rev().find(|p| p.window.load(Relaxed) != 0) { p.stop(); } }

pub(crate) fn answer(id: u64, choice: Choice) { for p in all().iter() { p.conflicts.answer(id, choice); } }

/// The status line while jobs run.
pub fn status_text() -> Option<String> {
    let jobs = all().clone();
    // what moves says more than what waits
    let p = jobs.iter().rev().find(|j| j.waits_for().is_none()).or(jobs.last())?;
    let (b, tb, f, tf) = (p.bytes.load(Relaxed), p.total_bytes.load(Relaxed), p.files.load(Relaxed), p.total_files.load(Relaxed));
    let secs = p.active_secs().max(0.1);
    let mut s = if jobs.len() > 1 {
        tf!("Операций с файлами: {}", "{} file operations", ja: "ファイル操作 {} 件", pt: "{} operações de arquivo", zh: "{} 个文件操作", cs: "Operace se soubory: {}", es: "{} operaciones de archivos", de: "{} Dateivorgänge", fr: "{} opérations sur les fichiers", tr: "{} dosya işlemi", tw: "{} 個檔案作業", ko: "파일 작업 {}개", uk: "Операцій із файлами: {}", id: "{} operasi berkas", jobs.len()) + "  \u{00B7}  " + &p.what
    } else {
        p.what.clone()
    };
    if tf > 0 {
        let count = tf!("файлов: {} из {}", "{} of {} files", ja: "{} 個中 {}", pt: "{} de {} arquivos", zh: "第 {} 个文件，共 {} 个", es: "{} de {} archivos", de: "{} von {} Dateien", fr: "{} sur {} fichiers", tr: "{} / {} dosya", tw: "第 {} 個檔案，共 {} 個", uk: "{} з {} файлів", id: "{} dari {} berkas", shown_files(f, tf), tf);
        s += &format!("  \u{00B7}  {count}");
    }
    if tb > 0 {
        s += &format!("  \u{00B7}  {}", tf!("{} из {} ({}%)  \u{00B7}  {}/с", "{} of {} ({}%)  \u{00B7}  {}/s", ja: "{}/{} ({}%)  \u{00B7}  {}/秒", pt: "{} de {} ({}%)  \u{00B7}  {}/s", zh: "{} / {}（{}%）  \u{00B7}  {}/秒", es: "{} de {} ({}%)  \u{00B7}  {}/s", de: "{} von {} ({}%)  ·  {}/s", fr: "{} sur {} ({} %)  ·  {}/s", tr: "{} / {} (%{})  ·  {}/sn", tw: "{} / {}（{}%）  \u{00B7}  {}/秒", uk: "{} із {} ({}%)  \u{00B7}  {}/с", id: "{} dari {} ({}%)  \u{00B7}  {}/dtk", size_text(b), size_text(tb), b * 100 / tb.max(1), size_text((b as f64 / secs) as u64)));
    }
    if p.is_paused() {
        s += &format!("  \u{00B7}  {}", t!("пауза", "Paused", ja: "一時停止中", pt: "Pausado", zh: "已暂停", es: "En pausa", de: "Angehalten", fr: "En pause", tr: "Duraklatıldı", tw: "已暫停", uk: "пауза", id: "Dijeda"));
    }
    Some(s + "\u{2026}")
}
