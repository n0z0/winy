//! "Make this an office folder" in the menu of a folder (`common::lend`). The work is `Winy.exe lend …`, for which Windows asks.
use super::*;
use std::{sync::Mutex, thread::JoinHandle};
use winy_common::lend::{self, Change};

pub(crate) const MENU_OFFICE: u32 = 0x9022;

/// What the menu offers for the selection.
pub(crate) fn office_change(paths: &[PathBuf]) -> Option<Change> {
    let [p] = paths else { return None };
    (p.is_dir() && winy_common::install::self_exe().is_file()).then(|| lend::change_for(p))?
}

pub(crate) fn office_label(change: Change) -> &'static str {
    match change {
        Change::Add => t!("Сделать рабочей папкой", "Make this an office folder", ja: "業務フォルダーにする", pt: "Tornar pasta do trabalho", zh: "设为办公文件夹", es: "Convertir en carpeta de trabajo", de: "Als Arbeitsordner schützen", fr: "En faire un dossier de travail", tr: "İş klasörü yap", tw: "設為辦公資料夾", ko: "업무 폴더로 지정", uk: "Зробити робочою текою", id: "Jadikan folder kantor"),
        Change::Remove => t!("Больше не рабочая папка", "No longer an office folder", ja: "業務フォルダーを解除", pt: "Não é mais pasta do trabalho", zh: "取消办公文件夹", es: "Ya no es carpeta de trabajo", de: "Nicht mehr als Arbeitsordner schützen", fr: "Ne plus être un dossier de travail", tr: "Artık iş klasörü değil", tw: "取消辦公資料夾", ko: "업무 폴더 해제", uk: "Більше не робоча тека", id: "Bukan folder kantor lagi"),
    }
}

static AT_WORK: Mutex<Vec<JoinHandle<()>>> = Mutex::new(Vec::new());

/// On a thread: a large folder takes a while. Then the page with the office folders opens: it shows the folder and how the PC is
/// lent, or why it did not work. "No" to Windows' question changes nothing and opens nothing.
pub(crate) fn office_apply(h: HWND, folder: &Path, change: Change) {
    let (h, args) = (h as isize, lend::command(&lend::changed(folder, change)));
    let work = std::thread::spawn(move || {
        if !as_administrator(h as HWND, &winy_common::install::self_exe(), &args) {
            return;
        }
        winy_common::notices::tell(); // the bar shows its mark, or takes it away
        if !winy_common::settings::open_lend() {
            if let Some(why) = lend::failure() {
                // a message that belongs to a closed window does not appear
                warn(if unsafe { IsWindow(h as HWND) } != 0 { h as HWND } else { std::ptr::null_mut() }, &why);
            }
        }
    });
    AT_WORK.lock().unwrap_or_else(|e| e.into_inner()).push(work);
}

/// The last window closed in the meantime: the process stays until the answer was shown.
pub(crate) fn wait_for_office() {
    let all = std::mem::take(&mut *AT_WORK.lock().unwrap_or_else(|e| e.into_inner()));
    if !all.is_empty() { sh::clip_keep(); } // what was copied here is asked from this thread, and it only waits now
    for work in all {
        let _ = work.join();
    }
}

/// Waits for the end; false when it was not started.
fn as_administrator(h: HWND, exe: &Path, args: &str) -> bool {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::{INFINITE, WaitForSingleObject}, UI::Shell::SEE_MASK_NOCLOSEPROCESS};
    let (f, a, v) = (w(&exe.to_string_lossy()), w(args), w("runas"));
    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = SEE_MASK_NOCLOSEPROCESS;
    sei.hwnd = h;
    (sei.lpVerb, sei.lpFile, sei.lpParameters, sei.nShow) = (v.as_ptr(), f.as_ptr(), a.as_ptr(), SW_HIDE);
    unsafe {
        if ShellExecuteExW(&mut sei) == 0 || sei.hProcess.is_null() {
            return false;
        }
        WaitForSingleObject(sei.hProcess, INFINITE);
        CloseHandle(sei.hProcess);
    }
    true
}
