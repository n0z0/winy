//! One window, every folder a tab of it (#313): a start hands its folder to the window that is open on this virtual desktop. On until it
//! is switched off in the folder's menu; `--new-window` and "Open in new window" always make a window.
use super::*;
use windows_sys::Win32::{Foundation::CloseHandle, Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute}, System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject}};

/// The file is there = every folder gets a window of its own. (Up to 0.8.38 a file `single-window` switched the tabs on.)
pub(crate) fn separate_marker() -> PathBuf { mixed_marker().with_file_name("separate-windows") }

pub(crate) fn tabs_on() -> bool { !separate_marker().exists() }

/// Two folders opened at the same moment: the second start waits until the first one has its window.
pub(crate) struct Turn(windows_sys::Win32::Foundation::HANDLE);
impl Turn {
    fn take() -> Self {
        unsafe {
            let m = CreateMutexW(ptr::null(), 0, w(r"Local\WinyExplorerStart").as_ptr());
            if !m.is_null() { WaitForSingleObject(m, 2000); }
            Self(m)
        }
    }
}
impl Drop for Turn {
    fn drop(&mut self) {
        // not ours after a wait in vain: ReleaseMutex then only says no
        if !self.0.is_null() { unsafe { ReleaseMutex(self.0); CloseHandle(self.0); } }
    }
}

/// The window used last on this virtual desktop. Those on the others are cloaked: they stay there, and the screen with them.
fn open_window() -> HWND {
    let cls = w("RustExplorer");
    let mut h: HWND = ptr::null_mut();
    unsafe {
        loop {
            h = FindWindowExW(ptr::null_mut(), h, cls.as_ptr(), ptr::null());
            if h.is_null() { return h; }
            let mut cloaked = 0u32;
            DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut cloaked as *mut _ as _, 4);
            if IsWindowVisible(h) != 0 && cloaked == 0 { return h; }
        }
    }
}

/// None: the open window took the folder. Otherwise this start makes a window, and holds its turn until then.
pub(crate) fn turn_to_open(folder: bool) -> Option<Option<Turn>> {
    let turn = (folder && tabs_on()).then(Turn::take);
    (turn.is_none() || !give_to_open_window()).then_some(turn)
}

/// The window is there: the next start may look for it.
pub(crate) fn opened(h: HWND, turn: Option<Turn>, new_window: bool) {
    drop(turn);
    if !new_window { bring_tabs(h); }
}

/// How many folders this window has taken from other starts, as a property of the window: also a program with fewer rights may read it.
const TAKEN: &str = "WinyTabsTaken";
/// The open window's answer to WM_COPYDATA: the folder is in its queue, and `TAKEN` goes up when it gets there.
pub(crate) const TAB_QUEUED: isize = 2;
/// The same while the long menu is open: the folder comes when that ends, and nobody waits for it. (Up to 0.8.44 the only answer.)
pub(crate) const TAB_TAKEN: isize = 1;

/// 0 for a window that is gone.
fn taken(h: HWND) -> usize { unsafe { GetPropW(h, w(TAKEN).as_ptr()) as usize } }

/// It was asked to close, by a program or by the taskbar, and did not get to that yet: a folder behind it in the queue would be lost.
pub(crate) fn closes(h: HWND) -> bool {
    let waits = |m: u32| unsafe {
        let mut msg = std::mem::zeroed::<MSG>();
        (PeekMessageW(&mut msg, h, m, m, PM_NOREMOVE) != 0).then_some(msg)
    };
    waits(WM_CLOSE).is_some() || waits(WM_SYSCOMMAND).is_some_and(|m| m.wParam as u32 & 0xFFF0 == SC_CLOSE)
}

/// The queue got to the folder of another start.
pub(crate) fn tab_taken(h: HWND) { unsafe { SetPropW(h, w(TAKEN).as_ptr(), (taken(h) + 1) as _) }; }

/// Asks every 10 ms, up to 2.5 s, whether the folder was taken.
fn wait_until(mut done: impl FnMut() -> bool, mut pause: impl FnMut()) -> bool {
    (0..250).any(|_| done() || { pause(); false })
}

/// Hands this start's folder to the open window as a tab; false = there is none, it does not answer, or it answers and never gets to
/// the folder: now and then a window still answered what was sent to it and no longer took what was in its queue, and the folder was lost.
fn give_to_open_window() -> bool {
    use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
    let (dir, name) = window_target();
    let dir = if this_pc(&dir) || sh::is_portable(&dir) { dir } else { std::path::absolute(&dir).unwrap_or(dir) };
    let text = w(&format!("{}\0{}", dir.display(), name.unwrap_or_default()));
    unsafe {
        let open = open_window();
        if open.is_null() { return false; }
        let mut pid = 0;
        GetWindowThreadProcessId(open, &mut pid);
        AllowSetForegroundWindow(pid);
        let c = COPYDATASTRUCT { dwData: TAB_MAGIC, cbData: (text.len() * 2) as u32, lpData: text.as_ptr() as *mut _ };
        let (mut r, before) = (0usize, taken(open));
        if SendMessageTimeoutW(open, WM_COPYDATA, 0, &c as *const _ as isize, SMTO_ABORTIFHUNG, 3000, &mut r) == 0 { return false; }
        r as isize == TAB_TAKEN || r as isize == TAB_QUEUED && wait_until(|| taken(open) > before, || std::thread::sleep(std::time::Duration::from_millis(10)))
    }
}

/// A folder that has a tab already comes to the front, any other gets a new one.
pub(crate) fn tab_show(h: HWND, dir: PathBuf) {
    let (at, active) = ST.with_borrow(|st| (st.tabs.iter().position(|t| pins::same_path(&t.dir, &dir)), st.active));
    match at {
        Some(i) if i != active => choose::to_front(h, i), // at once: a file in it may be picked next
        Some(_) if !ui::searching() => {}
        Some(_) => { load(h, dir); }
        None => tab_insert(h, usize::MAX, dir, true),
    }
}

/// Opens `dir` in a window of its own; false (and a message) when it could not be started.
pub(crate) fn window_open(h: HWND, dir: &Path) -> bool {
    let Err(e) = new_window(dir) else { return true };
    warn(h, &tf!("Не удалось открыть новое окно: {}", "Couldn't open a new window: {}", ja: "新しいウィンドウを開けませんでした: {}", pt: "Não foi possível abrir uma nova janela: {}", zh: "无法打开新窗口：{}", es: "No se pudo abrir una ventana nueva: {}", de: "Neues Fenster konnte nicht geöffnet werden: {}", fr: "Impossible d’ouvrir une nouvelle fenêtre : {}", tr: "Yeni pencere açılamadı: {}", tw: "無法開啟新視窗：{}", ko: "새 창을 열 수 없습니다: {}", uk: "Не вдалося відкрити нове вікно: {}", id: "Jendela baru tidak bisa dibuka: {}", e));
    false
}

/// Opens `dir` in a window of its own, the way the explorer was started.
fn new_window(dir: &Path) -> std::io::Result<()> {
    let mut cmd = std::process::Command::new(env::current_exe()?);
    cmd.arg("--new-window");
    if !dir.as_os_str().is_empty() { cmd.arg(dir); }
    cmd.spawn().map(|_| ())
}

fn kept_file() -> PathBuf { mixed_marker().with_file_name("tabs-to-open") }

fn kept_lines(tabs: &[PathBuf], active: usize) -> String {
    tabs.iter().enumerate().map(|(i, d)| format!("{}{}\n", if i == active { '*' } else { ' ' }, d.display())).collect()
}

/// What `kept_lines` of one or more windows wrote, each folder once, and which one is shown.
fn kept_tabs(s: &str) -> (Vec<PathBuf>, usize) {
    let (mut tabs, mut active) = (Vec::<PathBuf>::new(), 0);
    for l in s.lines() {
        let Some(dir) = l.strip_prefix(['*', ' ']).filter(|d| !d.is_empty()).map(PathBuf::from) else { continue };
        let at = tabs.iter().position(|t| pins::same_path(t, &dir)).unwrap_or_else(|| { tabs.push(dir); tabs.len() - 1 });
        if l.starts_with('*') { active = at; }
    }
    (tabs, active)
}

/// An update closes this window and starts it again (Winy, not a sign-out): its tabs are written down for that.
pub(crate) fn keep_tabs() {
    use std::io::Write;
    let (tabs, active) = ST.with_borrow(|st| (st.tabs.iter().map(|t| t.dir.clone()).collect::<Vec<_>>(), st.active));
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(kept_file()) { let _ = f.write_all(kept_lines(&tabs, active).as_bytes()); }
}

/// The first window after that update has them again.
fn bring_tabs(h: HWND) {
    let (file, mine) = (kept_file(), kept_file().with_extension(std::process::id().to_string()));
    if fs::rename(&file, &mine).is_err() { return; }
    let fresh = fs::metadata(&mine).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() < 300);
    let (tabs, active) = kept_tabs(&fs::read_to_string(&mine).unwrap_or_default());
    let _ = fs::remove_file(&mine);
    let Some(dir) = tabs.get(active).cloned().filter(|_| fresh) else { return };
    let bar = ST.with_borrow_mut(|st| {
        st.tabs = tabs.into_iter().map(Tab::new).collect();
        st.active = active;
        st.tab
    });
    ui::tab_came();
    load_or_near(h, &dir);
    tab_text(bar, 0, "", true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_is_never_taken_gets_a_window_after_a_while() {
        let (mut asked, mut pauses) = (0, 0);
        assert!(wait_until(|| { asked += 1; asked == 4 }, || pauses += 1));
        assert_eq!((asked, pauses), (4, 3));
        pauses = 0;
        assert!(!wait_until(|| false, || pauses += 1));
        assert_eq!(pauses, 250);
    }

    #[test]
    fn the_tabs_of_all_windows_come_back_once() {
        let one = kept_lines(&[r"C:\a".into(), r"C:\b ü".into()], 1);
        assert_eq!(kept_tabs(&one), (vec![r"C:\a".into(), r"C:\b ü".into()], 1));
        let two = one + &kept_lines(&[r"c:\A".into(), r"D:\".into()], 0);
        assert_eq!(kept_tabs(&two), (vec![r"C:\a".into(), r"C:\b ü".into(), r"D:\".into()], 0));
        assert_eq!(kept_tabs("\n*\nx"), (vec![], 0));
    }
}
