//! The programs were called `rust-...` and `rs-...` up to v0.8.31. An installed PC moves to the names below with its next update
//! (the installer's `moved.rs`); until the next sign-in the old programs may still be running beside the new ones.
use crate::proc;

/// Old and new place of every program under Program Files.
pub const MOVED: [(&str, &str); 11] = [
    (r"rust-explorer\rust-explorer.exe", r"winy-explorer\winy-explorer.exe"),
    (r"rust-explorer\rs-shell.exe", r"winy-explorer\winy-shell.exe"),
    (r"winy-files\rs-files.exe", r"winy-files\winy-files.exe"),
    (r"rust-settings\rust-settings.exe", r"winy-settings\winy-settings.exe"),
    (r"rust-settings\rs-wallpaper.exe", r"winy-settings\winy-wallpaper.exe"),
    (r"rust-shortcuts\rust-shortcuts.exe", r"winy-shortcuts\winy-shortcuts.exe"),
    (r"rs-search\rs.exe", r"winy-search\winy-search.exe"),
    (r"rs-search\rs-launcher.exe", r"winy-search\winy-launcher.exe"),
    (r"rtaskmgr\rtaskmgr-win32.exe", r"winy-taskmgr\winy-taskmgr.exe"),
    (r"rtaskmgr\rs-du.exe", r"winy-taskmgr\winy-cleaner.exe"),
    (r"rtaskmgr\debloat.exe", r"winy-taskmgr\debloat.exe"),
];

fn file(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

/// The name a program had before (`winy-shell.exe` -> `rs-shell.exe`); None for one that kept its name.
pub fn old_name(exe: &str) -> Option<&'static str> {
    MOVED.iter().find(|(old, new)| file(new).eq_ignore_ascii_case(exe) && file(old) != file(new)).map(|(old, _)| file(old))
}

/// Where the program at `path` was before; None when `path` is not one that moved.
pub fn old_path(path: &str) -> Option<String> {
    MOVED.iter().find_map(|(old, new)| {
        let at = path.len().checked_sub(new.len())?;
        let dir = path.get(..at).filter(|d| d.ends_with('\\'))?;
        path.get(at..)?.eq_ignore_ascii_case(new).then(|| format!("{dir}{old}"))
    })
}

/// Running processes of a program under its present name and the one before.
pub fn pids(exe: &str) -> Vec<u32> {
    let mut v = proc::pids(exe);
    v.extend(old_name(exe).into_iter().flat_map(proc::pids));
    v
}

/// `text` (a command line, a task, a target) with every old place under `base` (Program Files) turned into the new one, for the
/// programs that `there` says have arrived. None when nothing in it is old.
pub fn current(text: &str, base: &str, there: impl Fn(&str) -> bool) -> Option<String> {
    let base = base.trim_end_matches('\\');
    let mut s = text.to_string();
    for (old, new) in MOVED {
        let want = format!(r"{base}\{old}").to_ascii_lowercase(); // ASCII: byte positions stay those of `s`
        let mut from = 0;
        while let Some(i) = s.get(from..).and_then(|r| r.to_ascii_lowercase().find(&want)).map(|i| i + from) {
            let end = i + want.len();
            // "rs.exe.old" is another file
            if s[end..].starts_with(|c: char| c == '.' || c == '-' || c == '_' || c.is_alphanumeric()) || !there(new) {
                from = end;
                continue;
            }
            let to = format!(r"{base}\{new}");
            s.replace_range(i..end, &to);
            from = i + to.len();
        }
    }
    (s != text).then_some(s)
}

/// `current` for this PC. The place itself when it is not one of the old ones, or the new program is not there.
pub fn here(path: String) -> String {
    let base = crate::launch::program_files_dir();
    current(&path, &base, |new| std::path::Path::new(&base).join(new).is_file()).unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    const PF: &str = r"C:\Program Files";

    #[test]
    fn every_place_an_old_program_is_named_in_gets_the_new_one() {
        let all = |s: &str| current(s, PF, |_| true);
        assert_eq!(all("\"C:\\Program Files\\rust-explorer\\rust-explorer.exe\" \"%1\"").as_deref(), Some("\"C:\\Program Files\\winy-explorer\\winy-explorer.exe\" \"%1\""));
        assert_eq!(all(r"c:\program files\RTASKMGR\rtaskmgr-win32.exe").as_deref(), Some(r"C:\Program Files\winy-taskmgr\winy-taskmgr.exe"));
        assert_eq!(all(r"<Command>C:\Program Files\rs-search\rs.exe</Command><Arguments>-d C --serve</Arguments>").as_deref(),
            Some(r"<Command>C:\Program Files\winy-search\winy-search.exe</Command><Arguments>-d C --serve</Arguments>"));
        assert_eq!(all(r"C:\Program Files\rs-search\rs.exe|C:\Program Files\rs-search\rs.exe").map(|s| s.matches("winy-search.exe").count()), Some(2));
        assert_eq!(all(r"É C:\Program Files\rust-settings\rust-settings.exe É").as_deref(), Some(r"É C:\Program Files\winy-settings\winy-settings.exe É"));
    }

    #[test]
    fn other_programs_and_ones_that_have_not_arrived_stay() {
        let all = |s: &str| current(s, PF, |_| true);
        for s in [r"C:\Program Files\rs-search\rs.exe.old", r"D:\rs-search\rs.exe", r"C:\Program Files\topbar\topbar.exe", r"C:\Program Files\winy-search\winy-search.exe", ""] {
            assert_eq!(all(s), None, "{s}");
        }
        assert_eq!(current(r"C:\Program Files\rs-search\rs.exe", PF, |_| false), None);
    }

    #[test]
    fn old_names_are_found_from_the_new_ones() {
        assert_eq!(old_name("winy-shell.exe"), Some("rs-shell.exe"));
        assert_eq!(old_name("debloat.exe"), None);
        assert_eq!(old_name("topbar.exe"), None);
        assert_eq!(old_path(r"c:\program files\winy-search\winy-search.exe").as_deref(), Some(r"c:\program files\rs-search\rs.exe"));
        assert_eq!(old_path(r"c:\program files\topbar\topbar.exe"), None);
        assert_eq!(old_path("x"), None);
    }
}
