//! Whether a file lies in a folder. Only the text of the paths is compared: short 8.3 names and links are not followed.
//! That a file lies in the Windows folder is no sign of trust: C:\Windows\Temp can be written by everybody.

/// Whether `path` is `dir` itself or lies in it: C:\Windows2 is not in C:\Windows. No allocation: Task Manager asks for every
/// process at every tick.
pub fn inside(path: &str, dir: &str) -> bool {
    let (path, dir) = (plain(path), plain(dir).trim_end_matches(['\\', '/']));
    if dir.is_empty() || path.split(['\\', '/']).any(|part| part == "..") {
        return false;
    }
    let mut p = path.chars().flat_map(low);
    dir.chars().flat_map(low).all(|c| p.next() == Some(c)) && matches!(p.next(), None | Some('\\'))
}

fn low(c: char) -> std::char::ToLowercase {
    (if c == '/' { '\\' } else { c }).to_lowercase()
}

/// Without the \\?\ or \??\ in front of a drive letter.
fn plain(p: &str) -> &str {
    for head in [r"\\?\", r"\??\"] {
        if let Some(rest) = p.strip_prefix(head) {
            if rest.as_bytes().get(1) == Some(&b':') {
                return rest;
            }
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::inside;

    #[test]
    fn a_folder_ends_where_its_name_ends() {
        let win = r"C:\Windows";
        for p in [win, r"C:\Windows\", r"c:/WINDOWS/System32/a.exe", r"\\?\C:\Windows\a.exe", r"\??\C:\Windows\a.exe"] {
            assert!(inside(p, win), "{p}");
            assert!(inside(p, r"C:\Windows\"), "{p}");
        }
        for p in [r"C:\Windows2\a.exe", r"C:\WindowsApps\a.exe", r"C:\Win", r"D:\Windows\a.exe", r"C:\Windows\..\Users\a.exe", "", "a.exe", r"\\server\C:\Windows\a.exe"] {
            assert!(!inside(p, win), "{p}");
        }
        assert!(!inside(r"C:\Program Files (x86)\a.exe", r"C:\Program Files"));
        assert!(inside(r"C:\a.exe", r"C:\") && !inside(r"D:\a.exe", r"C:\"));
        assert!(inside(r"C:\ПАПКА\a.exe", r"c:\папка"));
        assert!(!inside(r"C:\a.exe", "") && !inside(r"\a.exe", r"\"), "no folder holds nothing");
    }
}
