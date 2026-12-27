//! Which programs that still run an old version may be started again now, and how. No Windows call, so it can be tested.

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Kind {
    /// Works in the background, nobody sees it: at once.
    Service,
    /// The bar, the desktop, the start window: always there, so waiting for them to be closed would be for ever. While nobody
    /// is at the PC.
    Shell,
    /// Has a window with somebody's work in it: until it is closed. Only the deadline of a critical update asks it to close.
    Window,
}

/// `exe`: the file name it has today, lower case. `desktop`: the copy of the file manager that draws the desktop.
pub fn kind(exe: &str, desktop: bool) -> Kind {
    match exe {
        "winy-search.exe" => Kind::Service,
        "topbar.exe" | "reshell.exe" | "winy-shell.exe" | "winy-launcher.exe" => Kind::Shell,
        "winy-explorer.exe" if desktop => Kind::Shell,
        _ => Kind::Window,
    }
}

/// `away`: nobody has touched the PC for a while. `due`: the deadline of a critical update has passed.
pub fn restart_now(kind: Kind, away: bool, due: bool) -> bool {
    match kind {
        Kind::Service => true,
        Kind::Shell => away || due,
        Kind::Window => due,
    }
}

/// What follows the program in its command line.
pub fn arguments(cmdline: &str) -> &str {
    let s = cmdline.trim_start();
    match s.strip_prefix('"') {
        Some(rest) => rest.split_once('"').map_or("", |(_, a)| a),
        None => s.split_once(' ').map_or("", |(_, a)| a),
    }
    .trim()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_work_is_only_touched_by_a_deadline() {
        for exe in ["wintools.exe", "winy-files.exe", "winy-settings.exe", "winy-taskmgr.exe", "winy-drop.exe", "photoview.exe", "a-new-program.exe"] {
            let k = kind(exe, false);
            assert!(!restart_now(k, false, false) && !restart_now(k, true, false), "{exe}");
            assert!(restart_now(k, false, true), "{exe}");
        }
        assert_eq!(kind("winy-explorer.exe", false), Kind::Window, "a folder window");
    }

    #[test]
    fn the_shell_waits_until_nobody_looks_and_the_search_does_not_wait() {
        for (exe, desktop) in [("topbar.exe", false), ("winy-shell.exe", false), ("winy-explorer.exe", true)] {
            assert!(!restart_now(kind(exe, desktop), false, false) && restart_now(kind(exe, desktop), true, false), "{exe}");
        }
        assert!(restart_now(kind("winy-search.exe", false), false, false));
    }

    #[test]
    fn arguments_come_after_a_quoted_or_a_plain_program() {
        assert_eq!(arguments(r#""C:\Program Files\wintools\wintools.exe" notepad "C:\a b.txt""#), r#"notepad "C:\a b.txt""#);
        assert_eq!(arguments(r"C:\x\topbar.exe --a  b"), "--a  b");
        assert_eq!((arguments(r#""C:\x.exe""#), arguments("x.exe"), arguments("")), ("", "", ""));
    }
}
