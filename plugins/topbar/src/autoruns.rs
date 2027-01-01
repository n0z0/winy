//! A notice when something new starts by itself (`common::autoruns`): a Run key, a Startup folder, a service or a task. A thread
//! sleeps until Windows says that one of those places changed: no polling. Windows' and Winy's own are told like any other.
use super::*;

mod back;
mod mismatch;

use std::{sync::Mutex, time::Duration};
use windows_sys::Win32::{
    Foundation::WAIT_OBJECT_0,
    Storage::FileSystem::{FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FindFirstChangeNotificationW, FindNextChangeNotification},
    System::{Registry::*, Threading::{CreateEventW, INFINITE, WaitForMultipleObjects, WaitForSingleObject}},
};
use winy_common::{autoruns::{self, Entry, gone}, bait, notices::{self, Kind, Notice}, signature};

/// The sign-in is busy enough; what was added while the PC was off can wait this long.
const AFTER_START: Duration = Duration::from_secs(60);
/// Setups write many entries in a row: they become one notice.
const SETTLE: Duration = Duration::from_secs(4);
/// At most one look in this time, whatever Windows does with its own tasks.
const REST: Duration = Duration::from_secs(30);
const SHOWN: usize = 3;

static NEW: Mutex<Vec<Notice>> = Mutex::new(Vec::new());

enum Place {
    /// (key, with its subkeys, what to watch)
    Key(HKEY, i32, u32),
    Folder,
}

struct Watch {
    place: Place,
    event: HANDLE,
    tasks: bool,
}

impl Watch {
    unsafe fn key(path: &str, deep: bool, what: u32, tasks: bool) -> Option<Watch> {
        let (root, sub) = path.split_once('\\')?;
        let root = if root == "HKCU" { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE };
        let mut k = null_mut();
        let run = root == HKEY_CURRENT_USER && matches!(sub.rsplit("CurrentVersion").next(), Some(r"\Run" | r"\RunOnce"));
        // a new account has no such key, and one that is made later would not be seen: made empty, as Windows makes it
        let open = if run { RegCreateKeyExW(root, wide(sub).as_ptr(), 0, null(), 0, KEY_NOTIFY, null(), &mut k, null_mut()) } else { RegOpenKeyExW(root, wide(sub).as_ptr(), 0, KEY_NOTIFY, &mut k) };
        (open == 0).then(|| Watch { place: Place::Key(k, deep as i32, what), event: CreateEventW(null(), 0, 0, null()), tasks })
    }

    unsafe fn arm(&self, first: bool) {
        match self.place {
            Place::Key(k, deep, what) => _ = RegNotifyChangeKeyValue(k, deep, what, self.event, 1),
            Place::Folder if !first => _ = FindNextChangeNotification(self.event),
            Place::Folder => {}
        }
    }
}

unsafe fn places() -> Vec<Watch> {
    let mut v: Vec<Watch> = autoruns::run_keys().iter().filter_map(|(p, ..)| Watch::key(p, false, REG_NOTIFY_CHANGE_LAST_SET, false)).collect();
    // Task Manager's switches
    v.extend(["HKCU", "HKLM"].iter().filter_map(|root| Watch::key(&format!(r"{root}\{}", winy_common::startup::APPROVED_KEY), true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, false)));
    v.extend(Watch::key(r"HKLM\SYSTEM\CurrentControlSet\Services", false, REG_NOTIFY_CHANGE_NAME, false));
    v.extend(Watch::key(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\TaskCache\Tree", true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, true));
    // a task that is switched on or off changes its file only, not that key: `TaskCache\Tasks` would also wake for each task that runs
    let files = format!(r"{}\System32\Tasks", winy_common::launch::windows_dir());
    let folders = autoruns::folders().into_iter().map(|(dir, _)| (dir.to_string_lossy().into_owned(), 0, FILE_NOTIFY_CHANGE_FILE_NAME, false));
    for (dir, deep, what, tasks) in folders.chain([(files, 1, FILE_NOTIFY_CHANGE_LAST_WRITE, true)]) {
        let h = FindFirstChangeNotificationW(wide(&dir).as_ptr(), deep, what);
        if !h.is_null() && h != INVALID_HANDLE_VALUE {
            v.push(Watch { place: Place::Folder, event: h, tasks });
        }
    }
    v
}

/// Waits for changes for as long as the bar runs.
pub(crate) fn start(bar: HWND) {
    let bar = bar as usize;
    shared::spawn(move || unsafe {
        std::thread::sleep(AFTER_START);
        watch(bar as HWND);
    });
}

unsafe fn watch(bar: HWND) {
    let on = places();
    on.iter().for_each(|w| w.arm(true)); // before the first look, so that nothing is missed in between
    notices::convert(autoruns::closed::for_an_old_one);
    look(bar, true, true);
    let events: Vec<HANDLE> = on.iter().map(|w| w.event).collect();
    while !events.is_empty() {
        let hit = WaitForMultipleObjects(events.len() as u32, events.as_ptr(), 0, INFINITE).wrapping_sub(WAIT_OBJECT_0) as usize;
        if hit >= on.len() {
            return;
        }
        std::thread::sleep(SETTLE);
        let (mut plain, mut tasks) = (false, false);
        for (i, w) in on.iter().enumerate() {
            if i == hit || WaitForSingleObject(w.event, 0) == WAIT_OBJECT_0 {
                w.arm(false);
                (plain, tasks) = (plain || !w.tasks, tasks || w.tasks);
            }
        }
        look(bar, plain, tasks);
        std::thread::sleep(REST);
    }
}

unsafe fn look(bar: HWND, plain: bool, tasks: bool) {
    let mut now = if plain { autoruns::plain() } else { vec![] };
    let all = if tasks { autoruns::tasks().unwrap_or_default() } else { vec![] };
    if tasks {
        autoruns::admin::keep(&all);
    }
    let whole = !all.is_empty() && winy_common::proc::elevated(); // else tasks are missing that are there
    now.extend(all);
    gone::note(&now, plain, whole);
    let back = back::look(&now);
    let again = |e: &Entry| back.iter().any(|b| b.name == e.name && b.file.eq_ignore_ascii_case(&e.file));
    let mut odd = mismatch::look(&now, plain && tasks);
    let mut asked = if autoruns::warn_on() { gone::returned(&now) } else { vec![] };
    asked.retain(|e| !again(e));
    let again = |e: &Entry| again(e) || asked.contains(e);
    let mut new = autoruns::first_seen(&now);
    new.retain(|e| !again(e) && !odd.iter().any(|o| o.file.eq_ignore_ascii_case(&e.file))); // told once, with what weighs more
    odd.retain(|e| !again(e));
    let wrong = |e: &Entry| Notice { command: e.command.clone(), how: e.how(), by: signature::Trust::Mismatch.code(), ..Notice::new(Kind::Mismatch, &e.name, &e.file) };
    let mut list: Vec<Notice> = odd.iter().map(wrong).collect();
    let told = |e: &Entry| Some(noticed(e)).filter(|n| n.by != signature::Trust::Mismatch.code()).unwrap_or_else(|| wrong(e));
    list.extend(back.iter().map(told));
    list.extend(asked.iter().map(told).map(|n| Notice { how: n.how.clone() + gone::BACK, ..n }));
    list.extend(new.iter().map(noticed));
    if !list.is_empty() {
        notices::add(&list.iter().map(autoruns::closed::for_the_list).collect::<Vec<_>>()); // kept, whether it can be shown now or not
        NEW.lock().unwrap().extend(list);
    }
    if !NEW.lock().unwrap().is_empty() {
        PostMessageW(bar, AUTORUNS, 0, 0);
    }
}

/// For the list, with who made it: Winy's own programs carry no signature.
fn noticed(e: &Entry) -> Notice {
    let windir = winy_common::launch::windows_dir();
    let ours = || winy_common::install::installed_components().iter().flat_map(|c| winy_common::install::component_exe_paths(c.0)).any(|p| p.to_string_lossy().eq_ignore_ascii_case(&e.file));
    let by = if e.file.is_empty() || e.file.contains('%') {
        signature::Trust::Unknown.code()
    } else if autoruns::is_tool(&e.command, &e.file, &windir) {
        "tool".into()
    } else if ours() {
        "winy".into()
    } else {
        signature::check(&e.file).code()
    };
    Notice { command: e.command.clone(), how: e.how(), by, ..Notice::new(Kind::Autorun, &e.name, &e.file) }
}

/// Who made it, on the notice's second line. Nothing for what needs more words: the page has them.
fn made_by(n: &Notice) -> String {
    match n.by.as_str() {
        "winy" => "Winy".into(),
        "tool" | "unknown" => String::new(),
        code => signature::Trust::from_code(code).text(),
    }
}

/// One line: the entry and its file. A task's folders say nothing to a person.
fn line(name: &str, file: &str) -> String {
    let last = |s: &str| s.rsplit('\\').next().unwrap_or(s).chars().take(48).collect::<String>();
    let (name, file) = (last(name), last(file));
    if file.is_empty() || name.eq_ignore_ascii_case(&file) { name } else { format!("{name} ({file})") }
}

/// Somebody wanted to know.
fn is_back(n: &Notice) -> &'static str {
    if n.how.ends_with(gone::BACK) { gone::back_text() } else { "" }
}

/// What hides its command goes first, with a word about it, then what somebody waits for: behind "+ 2" nobody would see that.
fn text(new: &[Notice]) -> String {
    let head = t!("Теперь запускается само", "Now starts by itself", ja: "自動で起動するようになりました", pt: "Agora inicia sozinho", zh: "现在会自行启动", es: "Ahora se inicia solo", de: "Startet jetzt von selbst", fr: "Démarre maintenant tout seul", tr: "Artık kendiliğinden başlıyor", tw: "現在會自行啟動", ko: "이제 스스로 시작됨", uk: "Тепер запускається саме", id: "Sekarang berjalan sendiri");
    let (odd, rest): (Vec<&Notice>, Vec<&Notice>) = new.iter().partition(|n| bait::encoded(&n.command).is_some());
    let hides = odd.len();
    let mut out = vec![head.to_string()];
    let (back, rest): (Vec<&Notice>, Vec<&Notice>) = rest.into_iter().partition(|n| !is_back(n).is_empty());
    for (i, n) in odd.into_iter().chain(back).chain(rest).take(SHOWN).enumerate() {
        out.extend([line(&n.name, &n.file), made_by(n), is_back(n).into()]);
        out.extend(bait::disguised().into_iter().filter(|_| i < hides).map(String::from));
    }
    if new.len() > SHOWN {
        out.push(format!("+ {}", new.len() - SHOWN));
    }
    out.retain(|l| !l.is_empty());
    out.join("\n")
}

/// Nothing waits any more: it was read on the page.
pub(crate) fn seen() {
    NEW.lock().unwrap().clear();
}

/// AUTORUNS: told now, or later when nothing may pop up. What does not match its signature goes first, in a notice of its own.
pub(crate) unsafe fn notice(bar: HWND) {
    noticed::sync(bar);
    if !autoruns::warn_on() {
        NEW.lock().unwrap().clear();
        return;
    }
    let new = NEW.lock().unwrap().clone();
    if new.is_empty() {
        return;
    }
    let odd: Vec<Notice> = new.iter().filter(|n| n.kind == Kind::Mismatch).cloned().collect();
    if !odd.is_empty() {
        if noticed::tell(bar, mismatch::text(&odd)) {
            NEW.lock().unwrap().retain(|e| !odd.contains(e));
            if odd.len() < new.len() {
                noticed::later(bar); // the others
            }
        }
        return;
    }
    if noticed::tell(bar, text(&new)) {
        NEW.lock().unwrap().retain(|e| !new.contains(e));
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, Notice, bait, gone, line, text};

    #[test]
    fn what_hides_its_command_is_told_first() {
        let n = |name: &str, command: &str| Notice { by: "tool".into(), command: command.into(), ..Notice::new(Kind::Autorun, name, r"C:\Windows\powershell.exe") };
        let mut list: Vec<Notice> = (0..6).map(|i| n(&format!("Plain{i}"), "powershell.exe -File a.ps1")).collect();
        let before = text(&list);
        assert!(!before.contains(bait::disguised()[0]) && !before.contains("\n\n") && before.lines().nth(1).unwrap().starts_with("Plain0"), "{before}");
        list.push(n("Odd", "powershell.exe -w hidden -enc dwBpAG4AeQAgAHQAZQBzAHQA"));
        let t = text(&list);
        let lines: Vec<&str> = t.lines().collect();
        assert!(lines[1].starts_with("Odd") && lines[2..4] == bait::disguised() && lines[4].starts_with("Plain0"), "{t}");
        assert!(!t.contains("winy test"), "the text itself is only on the page");
        list.push(Notice { how: format!("Timed{}", gone::BACK), ..n("Again", "powershell.exe -File a.ps1") });
        let t = text(&list);
        let lines: Vec<&str> = t.lines().collect();
        assert!(lines[4].starts_with("Again") && lines[5] == gone::back_text() && lines[6].starts_with("Plain0"), "{t}");
    }

    #[test]
    fn a_line_names_the_entry_and_its_file() {
        assert_eq!(line(r"\Vendor\Updater", r"C:\Vendor\up.exe"), "Updater (up.exe)");
        assert_eq!(line("up.exe", r"C:\Vendor\UP.exe"), "up.exe");
        assert_eq!(line("Thing", ""), "Thing");
    }
}
