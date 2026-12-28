//! Lending the PC: what the bar and Settings know about it. The account, the permissions and the change of the account are the
//! installer's (`src/install/lend`); everything here is only read, and only an administrator can write it.
use crate::reg;
use std::path::Path;

pub const NAME: &str = "Pinjam";
pub const STATE: &str = r"HKLM\SOFTWARE\Winy\lend";

/// The office folders; none while lending is not set up.
pub fn folders() -> Vec<String> {
    reg::get_text(STATE, "folders").unwrap_or_default().split('|').filter(|s| !s.is_empty()).map(String::from).collect()
}

/// The sites of the office: only they may get a file from these folders.
pub fn sites() -> Vec<String> {
    reg::get_text(STATE, "sites").unwrap_or_default().split('|').filter_map(crate::upload_guard::domain).collect()
}

/// The password of the account, where the rules of the PC demand one.
pub fn password() -> Option<String> {
    reg::get_text(STATE, "password").filter(|s| !s.is_empty())
}

/// Why the last attempt to set it up failed.
pub fn failure() -> Option<String> {
    reg::get_text(STATE, "failure").filter(|s| !s.is_empty())
}

/// Whether `path` is `parent` or lies in it.
pub fn inside(path: &str, parent: &str) -> bool {
    let (p, q) = (path.to_lowercase(), parent.trim_end_matches('\\').to_lowercase());
    p == q || p.strip_prefix(&q).is_some_and(|rest| rest.starts_with('\\'))
}

/// A folder that Windows or every account needs cannot be closed to an account, nor one that holds such a folder.
pub fn needed_by_windows(path: &str, system: &[String]) -> bool {
    system.iter().any(|s| inside(path, s) || inside(s, path))
}

/// Folders that every account needs.
pub fn system_folders() -> Vec<String> {
    ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramData", "PUBLIC"].iter().filter_map(|v| std::env::var(v).ok()).collect()
}

/// What the menu of a folder offers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Change {
    Add,
    Remove,
}

/// None: it cannot be an office folder, or it lies in one and is closed with it.
pub fn change_for(folder: &Path) -> Option<Change> {
    let p = folder.to_str()?;
    let c = change(p, &folders(), &system_folders())?;
    (c == Change::Remove || fixed(&p[..3])).then_some(c)
}

fn change(path: &str, mine: &[String], system: &[String]) -> Option<Change> {
    let b = path.as_bytes();
    if b.len() <= 3 || !b[0].is_ascii_alphabetic() || &b[1..3] != b":\\" {
        return None;
    }
    if mine.iter().any(|m| inside(path, m) && inside(m, path)) {
        return Some(Change::Remove);
    }
    (!mine.iter().any(|m| inside(path, m)) && !needed_by_windows(path, system)).then_some(Change::Add)
}

/// The office folders after that change.
pub fn changed(folder: &Path, change: Change) -> Vec<String> {
    let p = folder.to_string_lossy();
    let mut all = folders();
    match change {
        Change::Add => all.push(p.into_owned()),
        Change::Remove => all.retain(|f| !(inside(f, &p) && inside(&p, f))),
    }
    all
}

/// What `Winy.exe` is told, as administrator, so that these are the office folders.
pub fn command(folders: &[String]) -> String {
    // without its last backslash, which would take the closing quote with it ("D:" alone is refused with a reason)
    let list: Vec<String> = folders.iter().map(|f| format!("\"{}\"", f.replace('"', "").trim_end_matches('\\'))).collect();
    if list.is_empty() { "lend off".into() } else { format!("lend on {}", list.join(" ")) }
}

/// A name that people give a folder with the documents of their work.
fn sounds_like_work(name: &str) -> bool {
    const WORDS: &[&str] = &[
        "kantor", "kerja", "pekerjaan", "dinas", "perusahaan", "office", "work", "job", "company", "business", "corporate", "работа", "офис", "робота", "офіс", "仕事", "会社", "業務", "trabalho",
        "empresa", "escritório", "工作", "公司", "办公", "辦公", "trabajo", "oficina", "arbeit", "büro", "firma", "travail", "bureau", "iş", "ofis", "şirket", "업무", "회사", "직장",
    ];
    let n = name.to_lowercase();
    let latin = |w: &str| n.split(|c: char| !c.is_alphanumeric()).any(|x| x == w);
    WORDS.iter().any(|w| if w.chars().any(|c| c as u32 >= 0x3000) { n.contains(w) } else { latin(w) })
}

/// Folders that may be meant: the OneDrive of a company, and what sounds like work on another drive or among the documents.
pub fn suggestions() -> Vec<String> {
    let mut out: Vec<String> = std::env::var("OneDriveCommercial").into_iter().collect();
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let mut places: Vec<String> = ('C'..='Z').map(|d| format!("{d}:\\")).filter(|d| fixed(d)).collect();
    places.extend(["Documents", "Desktop", r"OneDrive\Documents", r"OneDrive\Desktop"].map(|d| format!("{home}\\{d}")));
    places.push(home);
    for p in places {
        let mut here: Vec<String> = std::fs::read_dir(&p).into_iter().flatten().flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && sounds_like_work(&e.file_name().to_string_lossy()))
            .map(|e| e.path().to_string_lossy().into_owned())
            .collect();
        here.sort();
        out.extend(here);
    }
    out.truncate(4);
    out
}

fn fixed(root: &str) -> bool {
    const DRIVE_FIXED: u32 = 3;
    let r: Vec<u16> = root.encode_utf16().chain([0]).collect();
    unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(r.as_ptr()) == DRIVE_FIXED }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_and_the_folder_of_all_profiles_stay_open() {
        let system = [r"C:\Windows".to_string(), r"C:\Program Files".into(), r"C:\Users\Public".into()];
        for (p, needed) in [(r"C:\Windows", true), (r"c:\windows\system32", true), (r"C:\Users", true), (r"C:\Users\ana\Kantor", false), (r"C:\Windows old", false), (r"D:\Kantor", false)] {
            assert_eq!(needed_by_windows(p, &system), needed, "{p}");
        }
    }

    #[test]
    fn the_menu_offers_what_can_be_done_with_the_folder() {
        let (mine, system) = ([r"D:\Kantor".to_string()], [r"C:\Windows".to_string(), r"C:\Users\Public".into()]);
        for (p, is) in [
            (r"D:\Foto", Some(Change::Add)), (r"d:\kantor", Some(Change::Remove)), (r"D:\Kantor\2026", None), (r"D:\Kantor2", Some(Change::Add)),
            (r"D:\", None), (r"C:\Users", None), (r"C:\Windows\Temp", None), (r"C:\Users\ana\Kerja", Some(Change::Add)), (r"\\server\share\x", None), ("shell:x", None), ("", None),
        ] {
            assert_eq!(change(p, &mine, &system), is, "{p}");
        }
    }

    #[test]
    fn the_command_names_every_folder_in_quotes() {
        assert_eq!(command(&[r"D:\Dokumen Kantor\".into(), r"E:\b".into()]), r#"lend on "D:\Dokumen Kantor" "E:\b""#);
        assert_eq!(command(&[]), "lend off");
    }

    #[test]
    fn a_folder_of_work_is_known_by_a_whole_word() {
        for (name, is) in [("Dokumen Kantor", true), ("KERJA-2026", true), ("Work", true), ("Büro", true), ("公司文件", true), ("Network", false), ("Homework", false), ("Foto", false), ("", false)] {
            assert_eq!(sounds_like_work(name), is, "{name}");
        }
    }
}
