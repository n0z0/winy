//! What Winy noticed about other programs, kept for later: a notice on the bar is gone after some seconds. The bar writes the list
//! (`%APPDATA%\Winy\notices.txt`, one line each, tabs between the fields), Settings shows it and says up to where it was read.
//! It never leaves this PC.
use std::{path::PathBuf, sync::{Mutex, atomic::{AtomicU32, Ordering::Relaxed}}};
use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, PostMessageW, RegisterWindowMessageW};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Now starts by itself.
    Autorun,
    /// Starts by itself, and its signature does not match the file.
    Mismatch,
    /// Microsoft Defender leaves it out, see `exclusions`.
    Exclusion,
    /// Used for the first time.
    Camera,
    Mic,
    /// A site where anyone can read what is uploaded.
    Upload,
    /// Sends how it is used to its maker, see `contacts`.
    Usage,
}

const KINDS: [(Kind, &str); 7] = [(Kind::Usage, "usage"), (Kind::Autorun, "autorun"), (Kind::Mismatch, "mismatch"), (Kind::Exclusion, "exclusion"), (Kind::Camera, "camera"), (Kind::Mic, "mic"), (Kind::Upload, "upload")];

#[derive(Clone, PartialEq, Debug)]
pub struct Notice {
    /// Milliseconds since 1970; also its name in the list, so no two are the same.
    pub at: u64,
    /// The same in local time: `2026-12-27 08:31`.
    pub when: String,
    pub kind: Kind,
    pub name: String,
    /// The program's file as a full path; empty when it is not known.
    pub file: String,
    pub command: String,
    /// How it starts, or an empty text.
    pub how: String,
    /// Who made it, as `signature::Trust::code` writes it; empty when nobody looked.
    pub by: String,
}

/// Older ones go.
const KEEP: usize = 200;

fn file(name: &str) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("Winy").join(name))
}

impl Notice {
    pub fn new(kind: Kind, name: &str, file: &str) -> Self {
        Self { at: 0, when: String::new(), kind, name: name.into(), file: file.into(), command: String::new(), how: String::new(), by: String::new() }
    }

    fn line(&self) -> String {
        let kind = KINDS.iter().find(|k| k.0 == self.kind).map_or("", |k| k.1);
        [&self.at.to_string(), &self.when, kind, &self.name, &self.file, &self.command, &self.how, &self.by].map(|s| s.replace(['\t', '\r', '\n'], " ")).join("\t")
    }

    fn parse(line: &str) -> Option<Self> {
        let f: Vec<&str> = line.split('\t').collect();
        let [at, when, kind, name, file, command, how, by] = f[..] else { return None };
        let kind = KINDS.iter().find(|k| k.1 == kind)?.0;
        Some(Self { at: at.parse().ok()?, when: when.into(), kind, name: name.into(), file: file.into(), command: command.into(), how: how.into(), by: by.into() })
    }
}

/// The list with the new ones at its end. Two of the same moment get different times.
fn with(old: &str, new: &[Notice], now: u64, when: &str) -> String {
    let mut all: Vec<Notice> = old.lines().filter_map(Notice::parse).collect();
    for n in new {
        let at = now.max(all.last().map_or(0, |l| l.at + 1));
        all.push(Notice { at, when: when.into(), ..n.clone() });
    }
    let skip = all.len().saturating_sub(KEEP);
    all[skip..].iter().map(|n| n.line() + "\n").collect()
}

/// Local time, `back` days ago.
pub(crate) fn local(back: u64) -> String {
    use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::{SystemInformation::GetLocalTime, Time::{FileTimeToSystemTime, SystemTimeToFileTime}}};
    unsafe {
        let mut t: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut t);
        let mut f = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        SystemTimeToFileTime(&t, &mut f);
        let n = ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64).saturating_sub(back * 86_400 * 10_000_000);
        FileTimeToSystemTime(&FILETIME { dwLowDateTime: n as u32, dwHighDateTime: (n >> 32) as u32 }, &mut t);
        format!("{:04}-{:02}-{:02} {:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute)
    }
}

/// As in `Notice::at`.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// The dates of today and yesterday, as they stand in `when`.
pub fn days() -> (String, String) {
    (local(0)[..10].into(), local(1)[..10].into())
}

/// The date so many days ago, as it stands in `when`.
pub fn day(back: u64) -> String {
    local(back)[..10].into()
}

static WRITING: Mutex<()> = Mutex::new(()); // the bar has a thread for each thing it watches

/// Each notice through `f`: for what an older version should not have written down.
pub fn convert(f: impl Fn(&Notice) -> Notice) {
    let _one = WRITING.lock();
    let Some((p, old)) = file("notices.txt").and_then(|p| std::fs::read_to_string(&p).ok().map(|t| (p, t))) else { return };
    let new: String = old.lines().map(|l| Notice::parse(l).map_or_else(|| l.to_string(), |n| f(&n).line()) + "\n").collect();
    if new != old {
        let _ = crate::style::write_atomic_bytes(&p, new.as_bytes());
    }
}

pub fn add(new: &[Notice]) {
    let _one = WRITING.lock();
    let Some(p) = file("notices.txt").filter(|_| !new.is_empty()) else { return };
    let now = now_ms();
    let text = with(&std::fs::read_to_string(&p).unwrap_or_default(), new, now, &local(0));
    let _ = p.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(p, text);
}

/// Newest first.
pub fn all() -> Vec<Notice> {
    let text = file("notices.txt").and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    text.lines().rev().filter_map(Notice::parse).collect()
}

fn news(all: Vec<Notice>, read: u64) -> Vec<Notice> {
    // the warning about a site came while the person was at it
    all.into_iter().filter(|n| n.at > read && n.kind != Kind::Upload).collect()
}

/// Those that nobody has looked at yet, newest first.
pub fn unread() -> Vec<Notice> {
    let read = file("notices-read.txt").and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    news(all(), read)
}

/// Everything up to now was looked at.
pub fn mark_read() {
    if let (Some(p), Some(last)) = (file("notices-read.txt"), all().first()) {
        let _ = std::fs::write(p, last.at.to_string());
        tell();
    }
}

pub fn clear() {
    if let Some(p) = file("notices.txt") {
        let _ = std::fs::remove_file(p);
        tell();
    }
}

/// The list or a switch for it changed, or something else that the bar shows.
pub fn tell() {
    unsafe { PostMessageW(HWND_BROADCAST, msg(), 0, 0) };
}

/// The broadcast message after the list was read or emptied: ask `unread()` again.
pub fn msg() -> u32 {
    static M: AtomicU32 = AtomicU32::new(0);
    match M.load(Relaxed) {
        0 => {
            let n: Vec<u16> = "WinyNoticesChanged\0".encode_utf16().collect();
            let m = unsafe { RegisterWindowMessageW(n.as_ptr()) };
            M.store(m, Relaxed);
            m
        }
        m => m,
    }
}

/// The program of Windows that this file could be mistaken for: its name differs in one or two letters (`nvchost.exe`,
/// `scvhost.exe`), or it is the same in a folder where Windows does not keep it. A known trick, and no proof of one.
pub fn lookalike(file: &str) -> Option<&'static str> {
    const REAL: [&str; 12] = ["svchost.exe", "lsass.exe", "csrss.exe", "winlogon.exe", "services.exe", "explorer.exe", "dllhost.exe", "conhost.exe", "taskhostw.exe", "rundll32.exe", "spoolsv.exe", "sihost.exe"];
    let path = file.to_lowercase();
    let (dir, name) = path.rsplit_once('\\')?;
    if REAL.contains(&name) {
        let own = [r"\windows", r"\windows\system32", r"\windows\syswow64"].iter().any(|d| dir.get(2..) == Some(d)) || dir.contains(r"\windows\winsxs\");
        return (!own).then(|| REAL.into_iter().find(|r| *r == name)).flatten();
    }
    REAL.into_iter().find(|r| near(name.trim_end_matches(".exe"), r.trim_end_matches(".exe")))
}

/// One letter changed, added or left out, or two neighbours swapped. Short names are too often close by chance.
fn near(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a == b || b.len() < 6 || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (x, y) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    x.len() <= 1 && y.len() <= 1 || x.len() == 2 && y.len() == 2 && x[0] == y[1] && x[1] == y[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(name: &str) -> Notice {
        Notice { command: "a\tb\nc".into(), how: "Service".into(), by: "+NVIDIA Corporation".into(), ..Notice::new(Kind::Autorun, name, r"C:\x y\up.exe") }
    }

    #[test]
    fn the_list_keeps_order_and_length_and_survives_damage() {
        let text = with("damaged\n1\t2\n", &[n("a"), n("b")], 5, "2026-12-27 08:31");
        let got: Vec<Notice> = text.lines().filter_map(Notice::parse).collect();
        assert_eq!(got.iter().map(|x| (x.at, x.name.as_str())).collect::<Vec<_>>(), [(5, "a"), (6, "b")]);
        assert_eq!((got[0].command.as_str(), got[0].by.as_str(), got[0].when.as_str()), ("a b c", "+NVIDIA Corporation", "2026-12-27 08:31"));
        let many = with(&text, &vec![n("c"); KEEP + 5], 5, "");
        assert_eq!((many.lines().count(), Notice::parse(many.lines().last().unwrap()).unwrap().at), (KEEP, 7 + KEEP as u64 + 4), "a clock set back does not mix them up");
    }

    #[test]
    fn only_what_came_after_the_last_look_is_new() {
        let all = vec![Notice { at: 9, ..n("c") }, Notice { at: 8, kind: Kind::Upload, ..n("site") }, Notice { at: 5, ..n("a") }];
        assert_eq!(news(all.clone(), 5).iter().map(|x| x.at).collect::<Vec<_>>(), [9]);
        assert!(news(all, 9).is_empty());
    }

    #[test]
    fn names_that_imitate_windows_are_seen() {
        for (file, like) in [(r"C:\ProgramData\x\nvchost.exe", "svchost.exe"), (r"C:\a\scvhost.exe", "svchost.exe"), (r"C:\a\svch0st.exe", "svchost.exe"), (r"C:\a\explorerr.exe", "explorer.exe"), (r"C:\Temp\svchost.exe", "svchost.exe")] {
            assert_eq!(lookalike(file), Some(like), "{file}");
        }
        for fine in [r"C:\Windows\System32\svchost.exe", r"C:\Windows\explorer.exe", r"C:\Program Files\NVIDIA Corporation\NvContainer\nvcontainer.exe", r"C:\x\host.exe", r"C:\x\service.exe.bak", "", "up.exe"] {
            assert_eq!(lookalike(fine), None, "{fine}");
        }
    }
}
