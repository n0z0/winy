//! Lending the PC: what the bar and Settings know about it. The account, the permissions and the change of the account are the
//! installer's (`src/install/lend`); everything here is only read, and only an administrator can write it.
use crate::reg;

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
    fn a_folder_of_work_is_known_by_a_whole_word() {
        for (name, is) in [("Dokumen Kantor", true), ("KERJA-2026", true), ("Work", true), ("Büro", true), ("公司文件", true), ("Network", false), ("Homework", false), ("Foto", false), ("", false)] {
            assert_eq!(sounds_like_work(name), is, "{name}");
        }
    }
}
