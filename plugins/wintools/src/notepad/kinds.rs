//! Which files the dialogs show, and what is shown of a file that is no text.
use std::path::Path;

/// The Open dialog shows every file first: a text file has any extension or none.
pub(super) const OPEN: &str = "*.*|*.*|*.txt|*.txt|";

/// What the Save dialog offers: the type the file has, else the one of its language (`files` as in `lang::LANGS`). The first
/// type is also what a name typed without an extension gets.
pub(super) fn save(path: Option<&Path>, files: &str) -> String {
    let ext = match path {
        Some(p) => p.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default(),
        None => files.split(' ').next().unwrap_or("").to_string(),
    };
    match ext.as_str() {
        e if e.eq_ignore_ascii_case("txt") => "*.txt|*.txt|*.*|*.*|".into(),
        // a name without an extension (Makefile) stays without one
        e if e.is_empty() || e.contains(['.', ';', '*', '?', '|']) => "*.*|*.*|*.txt|*.txt|".into(),
        e => format!("*.{e}|*.{e}|*.txt|*.txt|*.*|*.*|"),
    }
}

const SHOWN: usize = 1 << 20;

/// The start of a program, a picture or a database, for looking only: what is no letter is shown by a sign, so this text must
/// never be saved over the file. With it the title's note on how much of the file is shown, when that is not all.
pub(super) fn raw(bytes: &[u8]) -> (String, String) {
    let part = &bytes[..bytes.len().min(SHOWN)];
    let text = String::from_utf8_lossy(part).chars().map(|c| match c {
        '\r' | '\n' | '\t' => c,
        '\0'..='\x1f' => char::from_u32(0x2400 + c as u32).unwrap_or(c),
        '\x7f' => '\u{2421}',
        c => c,
    }).collect();
    let note = if part.len() < bytes.len() { format!(" (1 / {:.1} MB)", bytes.len() as f64 / SHOWN as f64) } else { String::new() };
    (text, note)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_keeps_its_type_when_saved() {
        let first = |p: Option<&str>, files: &str| save(p.map(Path::new), files).split('|').next().unwrap().to_string();
        assert_eq!(first(Some(r"C:\a\main.py"), "txt log"), "*.py");
        assert_eq!(first(Some(r"C:\a\NOTES.TXT"), "txt log"), "*.txt");
        assert_eq!(first(Some(r"C:\a\Makefile"), "mak mk"), "*.*");
        assert_eq!(first(Some(r"C:\a\.gitignore"), ""), "*.*");
        assert_eq!(first(None, "txt log"), "*.txt");
        assert_eq!(first(None, "json jsonc"), "*.json");
        assert!(OPEN.starts_with("*.*|"));
    }

    #[test]
    fn a_program_can_be_looked_at() {
        assert_eq!(raw(b"MZ\0\x01\x7f\r\nok"), ("MZ\u{2400}\u{2401}\u{2421}\r\nok".into(), String::new()));
        let (text, note) = raw(&vec![0xFF; 3 * SHOWN]);
        assert_eq!((text.chars().count(), note.as_str()), (SHOWN, " (1 / 3.0 MB)"));
    }
}
