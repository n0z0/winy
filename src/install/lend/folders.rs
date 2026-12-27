//! Which folder can be an office folder. No Windows call, so it can be tested.

/// How the person's choice is kept: "D:\Kantor\" and "d:/kantor" are the same folder. None: no full path on a drive.
pub(crate) fn clean(path: &str) -> Option<String> {
    let p = path.trim().trim_matches('"').replace('/', "\\");
    let b = p.as_bytes();
    let full = b.len() > 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\";
    let parts: Vec<&str> = p.get(3..)?.split('\\').filter(|s| !s.is_empty()).collect();
    let odd = |s: &&str| *s == "." || *s == ".." || s.ends_with([' ', '.']) || s.contains(['<', '>', '"', '|', '?', '*', ':']);
    (full && !parts.is_empty() && !parts.iter().any(odd)).then(|| format!("{}:\\{}", (b[0] as char).to_ascii_uppercase(), parts.join("\\")))
}

/// Whether `path` is `parent` or lies in it.
pub(crate) fn inside(path: &str, parent: &str) -> bool {
    let (p, q) = (path.to_lowercase(), parent.trim_end_matches('\\').to_lowercase());
    p == q || p.strip_prefix(&q).is_some_and(|rest| rest.starts_with('\\'))
}

/// A folder that Windows or every account needs cannot be closed to an account, nor one that holds such a folder.
pub(crate) fn needed_by_windows(path: &str, system: &[String]) -> bool {
    system.iter().any(|s| inside(path, s) || inside(s, path))
}

/// Without those that lie in another one.
pub(crate) fn outermost(mut all: Vec<String>) -> Vec<String> {
    all.sort_by_key(|p| p.len());
    let mut out: Vec<String> = vec![];
    for p in all {
        if !out.iter().any(|o| inside(&p, o)) {
            out.push(p);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_is_kept_in_one_form_and_a_whole_drive_is_none() {
        for (typed, is) in [
            (r"d:\Kantor", Some(r"D:\Kantor")), (r#" "D:/Kantor/2026/" "#, Some(r"D:\Kantor\2026")), (r"D:\\a\\b", Some(r"D:\a\b")),
            (r"D:\", None), ("D:", None), ("Kantor", None), (r"\\server\share\x", None), (r"D:\a\..\b", None), (r"D:\a:b", None), (r"D:\a.", None), ("", None), ("é", None),
        ] {
            assert_eq!(clean(typed).as_deref(), is, "{typed}");
        }
    }

    #[test]
    fn windows_and_the_folder_of_all_profiles_stay_open() {
        let system = [r"C:\Windows".to_string(), r"C:\Program Files".into(), r"C:\Users\Public".into()];
        for (p, needed) in [(r"C:\Windows", true), (r"c:\windows\system32", true), (r"C:\Users", true), (r"C:\Users\ana\Kantor", false), (r"C:\Windows old", false), (r"D:\Kantor", false)] {
            assert_eq!(needed_by_windows(p, &system), needed, "{p}");
        }
    }

    #[test]
    fn a_folder_in_a_folder_is_one() {
        let list = outermost(vec![r"D:\Kantor\a".into(), r"d:\kantor".into(), r"D:\Kantor2".into(), r"D:\Kantor".into()]);
        assert_eq!(list, [r"d:\kantor", r"D:\Kantor2"]);
    }
}
