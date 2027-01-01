//! Registry, Startup folders and services.
use super::{Entry, Source, Start, tasks::shortcut};
use crate::{reg, startup::{self, Scope}};
use std::path::PathBuf;

const CV: &str = r"Software\Microsoft\Windows\CurrentVersion";
const CV32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion";
const WINLOGON: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon";
const SERVICES: &str = r"HKLM\SYSTEM\CurrentControlSet\Services";

/// The folders of the PC behind these names, from Windows itself.
fn folder(name: &str) -> Option<String> {
    use crate::launch::{program_data_dir, program_files_dir, program_files_x86_dir, windows_dir};
    match name.to_ascii_lowercase().as_str() {
        "windir" | "systemroot" => Some(windows_dir()),
        "systemdrive" => windows_dir().get(..2).map(Into::into),
        "programfiles" | "programw6432" => Some(program_files_dir()),
        "programfiles(x86)" => Some(program_files_x86_dir()),
        "commonprogramfiles" | "commonprogramw6432" => Some(format!(r"{}\Common Files", program_files_dir())),
        "programdata" | "allusersprofile" => Some(program_data_dir()),
        _ => None,
    }
}

/// Who a command runs as. Windows expands `%windir%` with the variables of the account, and every program of the account can write
/// those: what runs is there then, not in the Windows folder. Services do not know them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Who {
    Account,
    Pc,
}

/// What a name between `%` means.
fn var(name: &str, who: Who) -> Option<String> {
    let Some(pc) = folder(name) else { return std::env::var(name).ok() };
    let own = reg::get_text(r"HKCU\Environment", name).filter(|v| who == Who::Account && !v.is_empty());
    Some(own.map_or(pc, |v| super::command::expand(&v, &|n| folder(n).or_else(|| std::env::var(n).ok()))))
}

fn there(path: &str) -> bool {
    std::path::Path::new(path).is_file()
}

/// The file behind a command line.
pub(super) fn file_of(command: &str, who: Who) -> String {
    super::resolve(command, &crate::launch::windows_dir(), &|n| var(n, who), &there)
}

/// The same for a task, which starts `program` in the folder `dir`.
pub(super) fn file_of_task(program: &str, dir: &str, who: Who) -> String {
    let file = file_of(program, who);
    if file.rsplit('\\').next().is_some_and(|n| n.contains('.')) { file } else { super::command::beside(program, dir, &|n| var(n, who), &there).unwrap_or(file) }
}

pub(super) fn entry(source: Source, name: String, command: String) -> Entry {
    let file = file_of(&command, if source == Source::Service { Who::Pc } else { Who::Account });
    Entry { source, name, command, file, last: String::new(), start: Start::default() }
}

/// The folders where only an administrator puts files, the Windows folder first. From Windows, not from the environment.
pub fn guarded() -> Vec<String> {
    use crate::launch::{program_files_dir, program_files_x86_dir, windows_dir};
    vec![windows_dir(), program_files_dir(), program_files_x86_dir()]
}

/// The keys whose values start programs, for reading and for watching: (path, scope of Task Manager's switches, source).
pub fn run_keys() -> Vec<(String, Option<Scope>, Source)> {
    let mut v = vec![];
    for scope in [Scope::HkcuRun, Scope::HklmRun, Scope::HklmRun32] {
        v.extend(scope.run_path().map(|p| (p, Some(scope), Source::Run)));
    }
    for (root, cv) in [("HKCU", CV), ("HKLM", CV), ("HKLM", CV32)] {
        v.push((format!(r"{root}\{cv}\RunOnce"), None, Source::Once));
    }
    for root in ["HKCU", "HKLM"] {
        v.push((format!(r"{root}\{CV}\Policies\Explorer\Run"), None, Source::Logon));
    }
    v
}

pub fn folders() -> Vec<(PathBuf, Scope)> {
    [Scope::HkcuStartupFolder, Scope::HklmStartupFolder].into_iter().filter_map(|s| Some((s.folder_path()?, s))).collect()
}

/// Everything but the scheduled tasks. Entries that are switched off do not start, so they are left out.
pub fn plain() -> Vec<Entry> {
    let mut out = vec![];
    for (path, scope, source) in run_keys() {
        for (name, command) in startup::parse_run_values(&reg::values(&path)) {
            if scope.is_none_or(|s| startup::is_approved(s, &name)) {
                out.push(entry(source, name, command));
            }
        }
    }
    for (dir, scope) in folders() {
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if !name.eq_ignore_ascii_case("desktop.ini") && startup::is_approved(scope, &name) {
                let path = f.path().display().to_string();
                let command = shortcut(&path).unwrap_or_else(|| format!("\"{path}\""));
                out.push(entry(Source::Folder, name, command));
            }
        }
    }
    for root in ["HKLM", "HKCU"] {
        for name in ["Shell", "Userinit"] {
            let value = reg::get_text(&format!(r"{root}\{WINLOGON}"), name).unwrap_or_default();
            for part in value.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                out.push(entry(Source::Logon, name.into(), part.into()));
            }
        }
    }
    out.extend(reg::subkeys(SERVICES).into_iter().filter_map(service));
    out
}

/// A program (no driver) that starts with Windows, but not the copy Windows makes of it for each user at every sign-in.
fn starts(start: u32, kind: u32) -> bool {
    start == 2 && kind & 0x30 != 0 && kind & 0x80 == 0
}

/// Whether the service starts with Windows now: the bar hears of new ones only.
pub fn service_starts(name: &str) -> bool {
    service(name.into()).is_some()
}

fn service(name: String) -> Option<Entry> {
    let key = format!(r"{SERVICES}\{name}");
    if !starts(reg::get_dword(&key, "Start")?, reg::get_dword(&key, "Type")?) {
        return None;
    }
    let command = reg::get_text(&key, "ImagePath")?;
    // svchost.exe only hosts: the service is a library
    let library = command.to_ascii_lowercase().contains("svchost.exe").then(|| reg::get_text(&format!(r"{key}\Parameters"), "ServiceDll").or_else(|| reg::get_text(&key, "ServiceDll"))).flatten();
    Some(entry(Source::Service, name, library.map_or(command, |l| format!("\"{l}\""))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folders_of_the_pc_do_not_come_from_the_environment() {
        let win = crate::launch::windows_dir();
        for who in [Who::Pc, Who::Account] {
            assert_eq!(file_of(r"%WinDir%\System32\x.exe", who), format!(r"{win}\System32\x.exe"), "{who:?}");
        }
        assert!(["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramData", "SystemDrive"].iter().all(|n| folder(n).is_some_and(|v| v.get(1..2) == Some(":"))));
        assert_eq!(var("winy no such name", Who::Account), None);
    }

    #[test]
    fn only_programs_that_start_with_windows() {
        assert!(starts(2, 0x10) && starts(2, 0x20) && starts(2, 0x110));
        assert!(!starts(3, 0x10), "on demand");
        assert!(!starts(2, 1), "a driver");
        assert!(!starts(2, 0xE0), "a user's copy has a new name at every sign-in");
        assert!(starts(2, 0x60), "its template does not");
    }
}
