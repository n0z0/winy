use crate::*;
use super::warn;

struct ShellMove {
    worker: std::thread::JoinHandle<Result<bool, String>>,
    clipboard: u32,
    since: u64, // how far the undo history was
    close: bool,
}

thread_local! {
    static MOVING: RefCell<Option<ShellMove>> = const { RefCell::new(None) };
}

pub(crate) const MOVE_TIMER: usize = 12;
pub(crate) const RESORT_TIMER: usize = 13; // sharing MOVE_TIMER's id made the re-sort unreachable

pub(crate) fn clipboard_sequence() -> u32 {
    unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}

fn folder_merge(paths: &[PathBuf], dir: &Path) -> bool {
    dir.is_absolute() && paths.iter().all(|p| p.is_absolute() && jobs::same_volume(p, dir))
        && paths.iter().any(|p| p.file_name().is_some_and(|name| dir.join(name).is_dir()))
}

fn start_move(h: HWND, paths: Vec<PathBuf>, dest: PathBuf, clipboard: u32) {
    // Install the completion check before starting. A full message queue cannot lose
    // the result, and the UI owns the handle until the worker has left its apartment.
    if unsafe { SetTimer(h, MOVE_TIMER, 50, None) } == 0 {
        return warn(h, &std::io::Error::last_os_error().to_string());
    }
    let owner = h as isize;
    let listed = jobs::Listed::new(jobs::moving().into(), jobs::Touches::paste(&paths, &dest, true), Some(clipboard));
    let since = listed.since();
    let worker = std::thread::Builder::new().spawn(move || {
        use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
        let _listed = listed; // until the files are there
        unsafe { OleInitialize(None) }.map_err(|e| e.to_string())?;
        let result = sh::fileop(owner as _, sh::Op::Move, &paths, &dest);
        unsafe { OleUninitialize() };
        match result {
            sh::Outcome::Done => Ok(true),
            sh::Outcome::Cancelled => Ok(false),
            sh::Outcome::Failed(e) => Err(e),
        }
    });
    match worker {
        Ok(worker) => MOVING.set(Some(ShellMove { worker, clipboard, since, close: false })),
        Err(e) => {
            unsafe { KillTimer(h, MOVE_TIMER) };
            warn(h, &e.to_string());
        }
    }
}

/// Closing the last window must not tear down a partial move or its dialog owner.
pub(crate) fn defer_move_close() -> bool {
    MOVING.with_borrow_mut(|m| m.as_mut().is_some_and(|job| { job.close = true; true }))
}

fn clear_cut(completed: bool, original: u32, current: u32) -> bool {
    completed && original != 0 && original == current
}

pub(crate) fn finish_move(h: HWND) {
    let Some(job) = MOVING.with_borrow_mut(|m| m.take_if(|job| job.worker.is_finished())) else { return };
    unsafe { KillTimer(h, MOVE_TIMER) };
    match job.worker.join() {
        Ok(Ok(done)) => {
            // A merged tree has no unambiguous inverse. Keep the undo stack on the UI thread.
            if done { record_unsupported_since(job.since); }
            if clear_cut(done, job.clipboard, clipboard_sequence()) { sh::clip_clear(); }
        }
        Ok(Err(e)) => { record_unsupported_since(job.since); warn(h, &e); }
        Err(_) => record_unsupported_since(job.since),
    }
    if job.close { unsafe { PostMessageW(h, WM_CLOSE, 0, 0) }; }
    else { refresh(h, &[]); } // also where it came from
}

/// Our own copier can take `paths` into `dir` directly: no name clash other than the items themselves, and writable.
pub(crate) fn direct_copy(paths: &[PathBuf], dir: &Path, cut: bool) -> bool {
    !(cut && paths.iter().all(|p| jobs::same_volume(p, dir)))
        && (cut || !paths.iter().any(|p| jobs::is_folder_link(p))) // what is behind the link is meant
        && jobs::can_fast_copy(paths, dir) && !jobs::clashes(paths, dir) && jobs::writable(dir)
        && (!cut || paths.iter().all(|p| jobs::may_go(p))) // else an administrator is asked for, before everything has been copied
}

/// What became of files that were to be brought into a folder. `Running`: a job or a worker does it, its end comes by itself.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Brought { Running, Done, No }

/// Without what was deleted or moved since it was copied, and what to say about that: the shell says nothing at all.
pub(crate) fn still_there(paths: Vec<PathBuf>) -> (Vec<PathBuf>, Option<String>) {
    let (gone, paths): (Vec<_>, Vec<_>) = paths.into_iter().partition(|p| !sh::is_portable(p) && is_missing(p));
    let text = gone.first().map(|p| {
        let more = if gone.len() > 1 { format!(" (+{})", gone.len() - 1) } else { String::new() };
        tf!("Этого больше нет: {}{}", "This is no longer there: {}{}", ja: "もうありません: {}{}", pt: "Isto não existe mais: {}{}", zh: "已不存在：{}{}", cs: "Už neexistuje: {}{}", es: "Esto ya no existe: {}{}", de: "Das gibt es nicht mehr: {}{}", fr: "Ceci n’existe plus : {}{}", tr: "Bu artık yok: {}{}", tw: "已不存在：{}{}", ko: "더 이상 없습니다: {}{}", uk: "Цього вже немає: {}{}", id: "Ini sudah tidak ada: {}{}", p.display(), more)
    });
    (paths, text)
}

/// Copies or moves `paths` into `dir`. `cut`: a move, with the number of the clipboard it came from (0: a drag).
/// Copies and moves to another drive run in our own copier (jobs.rs: parallel on SSDs, unbuffered for big files), next to whatever
/// else runs. Moves on the same drive (rename or merge), shell items, and folders that need elevation go through the shell.
pub(crate) fn bring(h: HWND, paths: Vec<PathBuf>, dir: &Path, cut: Option<u32>) -> Brought {
    if let Some(text) = still_there(vec![dir.to_path_buf()]).1 { warn(h, &text); return Brought::No; }
    let (paths, gone) = still_there(paths);
    let brought = if paths.is_empty() { Brought::No } else { bring_all(h, paths, dir, cut) };
    if let Some(text) = gone { warn(h, &text); }
    brought
}

fn bring_all(h: HWND, paths: Vec<PathBuf>, dir: &Path, cut: Option<u32>) -> Brought {
    // A running job uses the same files: this one waits for it as a job too, so that it is seen waiting, and is judged again when its
    // turn comes (jobs/by_shell.rs). The shell would start at once, on names that are only just being made.
    let waits = jobs::in_use(&jobs::Touches::paste(&paths, dir, cut.is_some()));
    if waits && sh::is_portable(&dir.to_path_buf()) { crate::undo::warn_busy(h); return Brought::No; } // a phone is known to this thread only
    // A plain rename finishes faster on the calling thread. Only a taken folder
    // name can turn this local move into a recursive shell merge.
    if let Some(clipboard) = cut.filter(|_| !waits && folder_merge(&paths, dir)) {
        if MOVING.with_borrow(Option::is_none) {
            start_move(h, paths, dir.to_path_buf(), clipboard);
        } else if !jobs::copy(h as isize, paths, dir.to_path_buf(), cut, true) { // a second one beside it
            return Brought::No;
        }
        return Brought::Running;
    }
    // a name taken by another file in `dir` goes to the shell, which asks what to do with it; our copier would only rename (#433).
    // A copy into the folder the file is already in is not a clash: our copier makes "name (2)" instead of the shell's
    // "source and destination names are the same" box.
    if waits || direct_copy(&paths, dir, cut.is_some()) {
        return if jobs::copy(h as isize, paths, dir.to_path_buf(), cut, waits) { Brought::Running } else { Brought::No };
    }
    if !shell_paste(h, cut.is_some(), &paths, dir) { return Brought::No; }
    if let Some(clipboard) = cut { cut_arrived(clipboard); }
    Brought::Done
}

/// Pastes what is on the system clipboard (files copied or cut here or in any other file manager), and shows what has come.
pub(crate) fn paste(h: HWND, dir: &Path) {
    if zipx::split_zip(dir).is_some() { // an archive is read-only here
        if sh::can_paste() { warn(h, in_archive_text()); }
        return;
    }
    let clipboard = clipboard_sequence();
    // this cut is already on its way (the clipboard keeps it until it has arrived)
    if jobs::moves(clipboard) { return; }
    // shortcut: "cut" on a phone pastes as a copy, the originals stay
    let Some((paths, cut)) = sh::clip_get() else {
        if !sh::can_paste() { return; } // text, or nothing at all
        match sh::paste_items(h, &dir.to_path_buf()) {
            sh::Outcome::Done => record_unsupported(), // shell items / virtual files: no paths to undo
            sh::Outcome::Cancelled => {}
            sh::Outcome::Failed(e) => warn(h, &e),
        }
        return reload(h);
    };
    let new: Vec<PathBuf> = paths.iter().filter_map(|p| p.file_name()).map(|n| dir.join(n)).collect();
    // the reading below drops it anyway; what is selected after this is the person's own
    if !desk() { unsafe { set_selection(&[], true) }; }
    let done = bring(h, paths, dir, cut.then_some(clipboard)) == Brought::Done;
    reload(h);
    if done { select_new(&new); }
}

/// Ctrl+C, Ctrl+X and their buttons. An error is said: else the next paste brings what was copied before.
pub(crate) fn to_clipboard(h: HWND, paths: &[PathBuf], cut: bool) {
    match real_paths(paths) {
        Ok(p) => if let Err(e) = sh::clip_set(h, &p, cut && !in_zip()) { warn(h, &e) },
        Err(e) => warn(h, &e),
    }
}

/// "Paste shortcut", as in Explorer: a `.lnk` in `dir` for each file or folder on the clipboard ("name - Shortcut",
/// numbered when taken). The clipboard keeps what it holds, also after a cut. Returns the shortcuts made.
pub(crate) fn paste_shortcuts(h: HWND, dir: &PathBuf) -> Vec<PathBuf> {
    if zipx::split_zip(dir).is_some() { return Vec::new(); } // an archive is read-only here
    let Some((paths, _)) = sh::clip_get() else { return Vec::new() };
    make_shortcuts(h, &paths, dir)
}

/// A shortcut in `dir` to each of `paths` ("Paste shortcut", "Create shortcut"). Returns the ones made.
pub(crate) fn make_shortcuts(h: HWND, paths: &[PathBuf], dir: &Path) -> Vec<PathBuf> {
    let mut made = Vec::new();
    for p in paths {
        match sh::create_shortcut(p, dir) {
            Ok(lnk) => made.push(lnk),
            Err(e) => {
                warn(h, &e); // one box, not one per item: the rest would fail the same way (a read-only folder)
                break;
            }
        }
    }
    made
}

/// Whether "Create shortcut" can work on `paths`, shown in `dir`: a drive, This PC and the Recycle Bin have no file to
/// point a `.lnk` at, and This PC is no folder to put one in.
pub(crate) fn can_make_shortcuts(paths: &[PathBuf], dir: &Path) -> bool {
    !this_pc(dir) && !paths.is_empty() && paths.iter().all(|p| p.is_absolute() && p.file_name().is_some() && !is_bin(p))
}

pub(crate) fn create_shortcut_label() -> &'static str {
    t!("Создать ярлык", "Create shortcut", ja: "ショートカットの作成", pt: "Criar atalho", zh: "创建快捷方式", cs: "Vytvořit zástupce", es: "Crear acceso directo", de: "Verknüpfung erstellen", fr: "Créer un raccourci", tr: "Kısayol oluştur", tw: "建立捷徑", ko: "바로 가기 만들기", uk: "Створити ярлик", id: "Buat pintasan")
}

pub(crate) fn paste_label() -> &'static str {
    t!("Вставить", "Paste", ja: "貼り付け", pt: "Colar", zh: "粘贴", cs: "Vložit", es: "Pegar", de: "Einfügen", fr: "Coller", tr: "Yapıştır", tw: "貼上", ko: "붙여넣기", uk: "Вставити", id: "Tempel")
}

pub(crate) fn paste_shortcut_label() -> &'static str {
    t!("Вставить ярлык", "Paste shortcut", ja: "ショートカットの貼り付け", pt: "Colar atalho", zh: "粘贴快捷方式", cs: "Vložit zástupce", es: "Pegar acceso directo", de: "Verknüpfung einfügen", fr: "Coller le raccourci", tr: "Kısayol yapıştır", tw: "貼上捷徑", ko: "바로 가기 붙여넣기", uk: "Вставити ярлик", id: "Tempel pintasan")
}

/// A job moved everything that was cut: the clipboard is emptied, unless something else was copied meanwhile.
pub(crate) fn cut_arrived(clipboard: u32) {
    if clear_cut(true, clipboard, clipboard_sequence()) { sh::clip_clear(); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taken_folder_name_routes_a_local_move_to_the_worker() {
        let dest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut from = vec![dest.join(r"level\Cargo.toml")]; // existing file, no folder merge
        assert!(!folder_merge(&from, dest));
        from.push(dest.join(r"level\src")); // the destination already has a src folder
        assert!(folder_merge(&from, dest));
        assert!(!folder_merge(&from, Path::new(r"Portable devices\phone")));
        assert!(!folder_merge(&[], dest));
        from.push(PathBuf::from(r"\\server\share\other"));
        assert!(!folder_merge(&from, dest));
    }

    #[test]
    fn shortcuts_are_offered_for_files_and_folders_only() {
        let dir = Path::new(r"C:\work");
        let (file, folder) = (dir.join("a.txt"), dir.join("sub"));
        assert!(can_make_shortcuts(&[file.clone(), folder], dir));
        assert!(!can_make_shortcuts(&[], dir));
        assert!(!can_make_shortcuts(&[PathBuf::from(r"D:\")], dir), "a drive has no name to give the shortcut");
        assert!(!can_make_shortcuts(&[file.clone(), PathBuf::from(BIN)], dir));
        assert!(!can_make_shortcuts(&[file], Path::new(THIS_PC)));
    }

    #[test]
    fn cancelled_or_superseded_cut_stays_on_clipboard() {
        assert!(clear_cut(true, 10, 10));
        assert!(!clear_cut(false, 10, 10));
        assert!(!clear_cut(true, 10, 11));
        assert!(!clear_cut(true, 0, 0));
    }
}

