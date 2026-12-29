//! The other names of Winy's own tools: people go on typing what Windows called the program. With the tools installed Start
//! leaves out the ones of Windows they stand for, so "notepad" would find nothing at all. Such a tool is found by the name
//! of the program it replaces too, and leads when that name is typed in full.

use crate::{Lang, tables};

/// (Russian name, English name, what else it is called, lower case). The names of the shortcuts are those of the installer
/// (`wintools_links.rs`), whose other languages are in `tables.rs`. Only the tools that take the place of a program in Start:
/// Paint, Clock and the recorder of Windows stay in the list beside Winy's.
const TOOLS: [(&str, &str, &[&str]); 7] = [
    // Windows' name of Notepad in each language, and Winypad as it sounds
    ("Winypad", "Winypad", &["notepad", "winipad", "блокнот", "メモ帳", "bloco de notas", "记事本", "記事本", "bloc de notas", "editor", "bloc-notes",
        "not defteri", "poznámkový blok", "메모장"]),
    ("Калькулятор Winy", "Winy Calculator", &["calculator"]),
    ("Редактор реестра Winy", "Winy Registry Editor", &["registry editor", "regedit"]),
    ("Просмотр событий Winy", "Winy Event Viewer", &["event viewer", "eventvwr"]),
    ("Диспетчер устройств Winy", "Winy Device Manager", &["device manager", "devmgmt"]),
    ("Управление дисками Winy", "Winy Disk Management", &["disk management", "diskmgmt"]),
    ("Плеер Winy", "Winy Player", &["media player"]),
];

/// What else the app `lower` (its name in lower case, in any language) is called. Empty for any app but Winy's tools.
pub fn of(lower: &str) -> &'static [&'static str] {
    if !lower.contains("winy") {
        return &[]; // nearly every app: no name is made for it
    }
    let is = |ru: &str, en: &str| {
        let mut lang = Lang::En.next();
        while lang != Lang::En {
            if tables::text(lang, en).is_some_and(|n| n.to_lowercase() == lower) {
                return true;
            }
            lang = lang.next();
        }
        ru.to_lowercase() == lower || en.to_lowercase() == lower
    };
    TOOLS.iter().find(|t| is(t.0, t.1)).map_or(&[], |t| t.2)
}

/// [`super::score_pre`] for an app with other names: the best match of all. Another name counts only from the start of one of
/// its words and from two letters on: "n" alone does not bring Winypad.
pub fn score(lower: &str, initials: &str, aka: &[&str], q: &str, q_chars: usize) -> Option<u8> {
    let own = super::score_pre(lower, initials, q, q_chars);
    if q_chars < 2 {
        return own;
    }
    aka.iter().filter_map(|a| super::score_pre(a, "", q, q_chars).filter(|s| *s < 2)).chain(own).min()
}

/// The launches an app ranks with: one that is called just what was typed leads its level, however often another is started.
pub fn launches(aka: &[&str], q: &str, uses: u32) -> u32 {
    if aka.contains(&q) { u32::MAX } else { uses }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_is_known_in_every_language_and_others_are_not() {
        for (ru, en, aka) in TOOLS {
            assert_eq!(of(&ru.to_lowercase()), aka);
            assert_eq!(of(&en.to_lowercase()), aka);
            assert!(aka.iter().all(|a| a.to_lowercase() == **a), "{en}: lower case");
        }
        assert_eq!(of("winy kalkulator"), ["calculator"]);
        assert_eq!(of("winy rechner"), ["calculator"]);
        assert!(of("notepad").is_empty() && of("winy paint").is_empty() && of("winy").is_empty());
    }

    #[test]
    fn another_name_is_matched_from_the_start_of_a_word() {
        let s = |q: &str| score("winypad", "w", of("winypad"), q, q.chars().count());
        assert_eq!((s("notepad"), s("note"), s("no"), s("winipad"), s("блок")), (Some(0), Some(0), Some(0), Some(0), Some(0)));
        assert_eq!((s("winy"), s("pad")), (Some(0), Some(3)), "its own name as before");
        assert_eq!((s("n"), s("otepad"), s("notepad++")), (Some(3), None, None), "one letter: only the n in Winypad");
    }
}
