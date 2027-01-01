//! What Windows shows only to an administrator stays out of the files that every program of this account can read. The bar has those
//! rights and reads the command of every task, and some have a password in it.
use super::{Source, Start, gone::is_task, known};
use crate::notices::Notice;

/// A task can have its arguments in the field for the program too: that is in quotes then, like a path with a space.
fn cut(quoted: &str) -> &str {
    let small = quoted.to_ascii_lowercase();
    let end = [".exe ", ".com ", ".cmd ", ".bat ", ".scr "].iter().filter_map(|x| small.find(x)).min().map(|i| i + 4);
    let whole = [".exe", ".com", ".cmd", ".bat", ".scr"].iter().any(|x| small.ends_with(x));
    let end = end.or_else(|| [" -", " /"].iter().filter_map(|x| small.find(x)).min().filter(|_| !whole));
    &quoted[..end.unwrap_or(quoted.len())]
}

/// The program alone, as `file_of_pc` takes it, and its file: a class id stays, a file is in quotes with its %names%. A task's file is
/// in quotes when it has a space. Without them only the first word can be it: to look for an ".exe" further on finds parts of the
/// arguments.
pub(super) fn without_arguments(command: &str, file: &str) -> (String, String) {
    if command.starts_with('{') {
        return (command.into(), file.into());
    }
    // then the quotes are right, whatever the name looks like. Only on a drive letter: asking for a file on a server would sign in there
    let there = file.as_bytes().get(1) == Some(&b':') && std::path::Path::new(file).is_file();
    let part = |s| if there { s } else { cut(s) };
    let program = match command.strip_prefix('"') {
        Some(quoted) => part(quoted.split('"').next().unwrap_or("")),
        None => command.split_whitespace().next().unwrap_or(""),
    };
    (format!("\"{program}\""), part(file).into())
}

/// How a task is remembered: its arguments only as a number that changes with them. An id has `#` for every digit, so one with digits
/// is written like this already.
pub(super) fn short(id: String) -> String {
    let Some((at, _)) = id.match_indices('|').nth(1).filter(|_| is_task(&id) && !id.bytes().any(|b| b.is_ascii_digit())) else { return id };
    let (head, command) = (&id[..at], &id[at + 1..]);
    let program = without_arguments(command, "").0;
    if program.trim_matches('"') == command.trim().trim_matches('"') {
        return id;
    }
    format!("{head}|{program} sha256:{}", &crate::store::sha256_hex(command.as_bytes())[..16])
}

/// Older versions wrote whole commands. False: they are still there, and nothing may be compared with them.
pub(super) fn shorten(list: &str) -> bool {
    let old = known::lines(list);
    let new = old.iter().cloned().map(short).collect();
    old == new || known::keep(list, &new)
}

/// For the list of what was told. Not for a command that hides what it does: to see that is worth more.
pub fn for_the_list(n: &Notice) -> Notice {
    shown(n, &|task| hidden(task) != Some(false))
}

/// For what an older version wrote down. The notice of a task that is not there any more stays as it is: it may be all that is left.
pub fn for_an_old_one(n: &Notice) -> Notice {
    shown(n, &|task| hidden(task) == Some(true))
}

fn shown(n: &Notice, hide: &dyn Fn(&str) -> bool) -> Notice {
    let mut n = n.clone();
    let task = [Source::Task, Source::Timed].iter().any(|s| format!("{s:?}") == Start::of_code(&n.how).0);
    if task && crate::bait::encoded(&n.command).is_none() && hide(&n.name) {
        let (program, file) = without_arguments(&n.command, &n.file);
        if program.trim_matches('"') != n.command.trim().trim_matches('"') {
            n.command = program + " \u{2026}";
        }
        n.file = file;
    }
    n
}

/// Whether the programs of this account may not read a task, unless they have administrator rights. None: it is not there, or nobody
/// can tell.
pub(super) fn hidden(task: &str) -> Option<bool> {
    let key = format!(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\TaskCache\Tree\{}", task.trim_start_matches('\\'));
    let who_may = crate::reg::values(&key).into_iter().find(|v| v.0.eq_ignore_ascii_case("SD"))?;
    may_read(&who_may.2).map(|yes| !yes)
}

/// As this account without its administrator rights.
fn may_read(sd: &[u8]) -> Option<bool> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{Foundation::CloseHandle, Security::*, Storage::FileSystem::*, System::Threading::{GetCurrentProcess, OpenProcessToken}};
    if sd.len() < size_of::<SECURITY_DESCRIPTOR_RELATIVE>() {
        return None;
    }
    let (mut own, mut less, mut asks) = (null_mut(), null_mut(), null_mut());
    let mut admins = [0u64; 9]; // SECURITY_MAX_SID_SIZE
    let mut size = size_of_val(&admins) as u32;
    let mut aligned = vec![0u64; sd.len().div_ceil(8)];
    let map = GENERIC_MAPPING { GenericRead: FILE_GENERIC_READ, GenericWrite: FILE_GENERIC_WRITE, GenericExecute: FILE_GENERIC_EXECUTE, GenericAll: FILE_ALL_ACCESS };
    let (mut used, mut given, mut yes) = ([0u64; 32], 0u32, 0i32);
    let mut room = size_of_val(&used) as u32;
    unsafe {
        std::ptr::copy_nonoverlapping(sd.as_ptr(), aligned.as_mut_ptr().cast(), sd.len());
        let sd = aligned.as_mut_ptr().cast();
        let admins = admins.as_mut_ptr().cast();
        let ok = IsValidSecurityDescriptor(sd) != 0
            && CreateWellKnownSid(WinBuiltinAdministratorsSid, null_mut(), admins, &mut size) != 0
            && OpenProcessToken(GetCurrentProcess(), TOKEN_DUPLICATE | TOKEN_QUERY, &mut own) != 0
            && CreateRestrictedToken(own, 0, 1, &SID_AND_ATTRIBUTES { Sid: admins, Attributes: 0 }, 0, null(), 0, null(), &mut less) != 0
            && DuplicateToken(less, SecurityIdentification, &mut asks) != 0
            && AccessCheck(sd, asks, FILE_GENERIC_READ, &map, used.as_mut_ptr().cast(), &mut room, &mut given, &mut yes) != 0;
        [own, less, asks].into_iter().filter(|h| !h.is_null()).for_each(|h| _ = CloseHandle(h));
        ok.then_some(yes != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_without_its_arguments() {
        for (task, file) in [
            (r"C:\S\b.vbs /pass:secret /server:nas.contoso.com", r"C:\S\b.vbs"),
            (r"C:\App\up -p secret -h a\b.exe", r"C:\App\up"),
            ("cmd /c x", "cmd"),
            (r#""C:\App\up.exe user secret""#, r"C:\App\up.exe"),
            (r#""C:\App\up -p secret" /x"#, r"C:\App\up"),
            (r#""C:\My App - 2\up.exe" /x"#, r"C:\My App - 2\up.exe"),
        ] {
            assert_eq!(without_arguments(task, "").0, format!("\"{file}\""));
        }
        assert_eq!(without_arguments("{0358B920}", "").0, "{0358B920}");
        let here = std::env::current_exe().unwrap().display().to_string();
        assert_eq!(without_arguments(&format!("\"{here}\" -p secret"), &here), (format!("\"{here}\""), here));
    }

    #[test]
    fn a_task_is_remembered_without_its_arguments() {
        let s = |id: &str| short(id.into());
        let one = s(r"Timed|\up|cmd.exe /c x -p secret");
        assert!(one.starts_with("Timed|\\up|\"cmd.exe\" sha256:") && one.len() == r#"Timed|\up|"cmd.exe" sha256:"#.len() + 16, "{one}");
        assert_eq!(s(&one), one, "once");
        assert_ne!(s(r"Timed|\up|cmd.exe /c x -p other"), one, "another command is told");
        for same in [r"Timed|\up*|c:\v#\up.exe", "Task|\\up|\"c:\\a b\\up.exe\"", r"Task|\up|*", "Run|a|cmd.exe /c x", "Service|s|a.exe -k x", "Timed"] {
            assert_eq!(s(same), same);
        }
    }

    #[test]
    fn a_password_of_a_task_is_not_in_the_list() {
        let n = |how: &str, command: &str| for_the_list(&Notice { how: how.into(), command: command.into(), ..Notice::new(crate::notices::Kind::Autorun, r"\winy-test\none", r"C:\a\up.exe") });
        let got = n("Timed 3 admin", r"C:\a\up.exe -p secret");
        assert_eq!((got.command.as_str(), got.file.as_str()), ("\"C:\\a\\up.exe\" \u{2026}", r"C:\a\up.exe"), "nobody knows who may read it");
        for (how, command) in [("Run", r"C:\a\up.exe -p x"), ("Timed", r"C:\a\up.exe"), ("Task", "powershell -enc dwBpAG4AeQAgAHQAZQBzAHQA")] {
            assert_eq!(n(how, command).command, command);
        }
        assert_eq!(for_the_list(&got).command, got.command, "once");
        let old = Notice { how: "Timed".into(), command: r"C:\a\up.exe -p x".into(), ..Notice::new(crate::notices::Kind::Autorun, r"\winy-test\none", r"C:\a\up.exe") };
        assert_eq!((for_an_old_one(&old).command, shown(&old, &|_| true).command), (old.command.clone(), got.command), "a task that is gone");
    }

    #[cfg(windows)]
    #[test]
    fn who_may_read_is_asked_without_administrator_rights() {
        use std::ptr::null_mut;
        use windows_sys::Win32::Security::{Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityDescriptorLength};
        let may = |text: &str| unsafe {
            let (text, mut sd) = (text.encode_utf16().chain([0]).collect::<Vec<_>>(), null_mut());
            assert_ne!(ConvertStringSecurityDescriptorToSecurityDescriptorW(text.as_ptr(), 1, &mut sd, null_mut()), 0);
            may_read(std::slice::from_raw_parts(sd.cast::<u8>(), GetSecurityDescriptorLength(sd) as usize))
        };
        assert_eq!(may("O:BAG:SYD:P(A;;FA;;;SY)(A;;FA;;;BA)"), Some(false), "for administrators");
        assert_eq!(may("O:BAG:SYD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FR;;;AU)"), Some(true), "for everybody who signs in");
        assert_eq!((may_read(&[]), may_read(&[1, 2, 3])), (None, None));
    }
}
