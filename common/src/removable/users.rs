//! Which programs have something open under a folder, for a disk that cannot be taken out yet. No list of every open file of the PC
//! is read: each file and folder is asked for by itself (FileProcessIdsUsingFileInformation, as the Restart Manager does), and
//! only when an attempt to have it alone failed. Nothing is read or changed, and no other program is touched.
use super::wide;
use std::{collections::VecDeque, os::windows::{ffi::OsStrExt, fs::MetadataExt}, path::{Path, PathBuf}, ptr::{null, null_mut}, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, ERROR_WRITE_PROTECT, GetLastError, HANDLE, INVALID_HANDLE_VALUE},
    Storage::FileSystem::*,
};

#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    fn NtQueryInformationFile(h: HANDLE, io: *mut [usize; 2], out: *mut usize, len: u32, class: i32) -> i32;
}
const PROCESS_IDS_USING_FILE: i32 = 47;
/// Windows itself: its caches, a shared folder.
const SYSTEM: u32 = 4;
const ENOUGH: usize = 4;

unsafe fn open(path: &[u16], access: u32, share: u32) -> Result<HANDLE, u32> {
    let h = CreateFileW(path.as_ptr(), access, share, null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, null_mut());
    if h == INVALID_HANDLE_VALUE { Err(GetLastError()) } else { Ok(h) }
}

/// Whether another program has it open. A file is asked for with the right to delete, which no virus scanner reads it for.
unsafe fn taken(path: &[u16], folder: bool) -> bool {
    let alone = |access| match open(path, access, 0) {
        Ok(h) => {
            CloseHandle(h);
            0
        }
        Err(e) => e,
    };
    let mut e = alone(if folder { FILE_LIST_DIRECTORY } else { DELETE });
    if !folder && matches!(e, ERROR_ACCESS_DENIED | ERROR_WRITE_PROTECT) {
        e = alone(FILE_READ_DATA);
    }
    e == ERROR_SHARING_VIOLATION
}

unsafe fn pids(path: &[u16]) -> Vec<u32> {
    let Ok(h) = open(path, FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE) else { return vec![] };
    let (mut b, mut io) = ([0usize; 256], [0usize; 2]); // their number, then the ids
    let r = NtQueryInformationFile(h, &mut io, b.as_mut_ptr(), size_of_val(&b) as u32, PROCESS_IDS_USING_FILE);
    CloseHandle(h);
    if r != 0 { return vec![] }
    b[1..].iter().take(b[0] as u32 as usize).map(|&p| p as u32).collect()
}

/// What the program calls itself ("Microsoft Word"), else its file name.
fn name(pid: u32) -> Option<String> {
    let exe = crate::proc::exe_path(pid)?;
    Some(described(&exe).unwrap_or_else(|| Path::new(&exe).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or(exe)))
}

fn described(exe: &str) -> Option<String> {
    let w = wide(exe);
    unsafe {
        let size = GetFileVersionInfoSizeW(w.as_ptr(), null_mut());
        let mut buf = vec![0u8; size as usize];
        if size == 0 || GetFileVersionInfoW(w.as_ptr(), 0, size, buf.as_mut_ptr().cast()) == 0 { return None; }
        let value = |key: &str| {
            let (mut p, mut n) = (null_mut(), 0u32);
            (VerQueryValueW(buf.as_ptr().cast(), wide(key).as_ptr(), &mut p, &mut n) != 0 && n > 0).then_some((p as *const u16, n as usize))
        };
        let (t, _) = value(r"\VarFileInfo\Translation").filter(|t| t.1 >= 4)?;
        let (p, n) = value(&format!(r"\StringFileInfo\{:04x}{:04x}\FileDescription", *t, *t.add(1)))?;
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n)).trim_matches(['\0', ' ']).to_string();
        (!s.is_empty() && s.chars().count() < 60).then_some(s)
    }
}

/// The names of the programs that run from `roots` or have something open there, none twice. Looks for `limit` at most and stops
/// when it knows a few; folders near the root first. Programs with more rights than ours can stay unnamed.
pub(super) fn of(roots: Vec<PathBuf>, limit: Duration) -> Vec<String> {
    let (end, own) = (Instant::now() + limit, std::process::id());
    let (mut found, mut names): (Vec<u32>, Vec<String>) = (vec![], vec![]);
    let mut add = |pid: u32| {
        if pid == own || pid == SYSTEM || found.contains(&pid) { return false; }
        found.push(pid);
        if let Some(n) = name(pid).filter(|n| !names.contains(n)) { names.push(n); }
        names.len() >= ENOUGH
    };
    for (pid, _) in crate::proc::list() {
        let runs_there = |exe: String| roots.iter().any(|r| Path::new(&exe.to_lowercase()).starts_with(r.to_string_lossy().to_lowercase()));
        if crate::proc::exe_path(pid).is_some_and(runs_there) { add(pid); }
    }
    let mut todo: VecDeque<(PathBuf, bool)> = roots.into_iter().map(|r| (r, true)).collect();
    while let Some((path, folder)) = todo.pop_front() {
        if Instant::now() >= end { break; }
        let w: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        if unsafe { taken(&w, folder) } && unsafe { pids(&w) }.into_iter().any(&mut add) { break; }
        if !folder { continue; }
        for e in std::fs::read_dir(&path).into_iter().flatten().flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 { todo.push_back((e.path(), m.is_dir())); }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};

    struct Ended(Child);
    impl Drop for Ended {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn start(c: &mut Command) -> Ended {
        Ended(c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap())
    }

    fn soon(root: &Path, want: impl Fn(&[String]) -> bool) -> Vec<String> {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let v = of(vec![root.to_path_buf()], Duration::from_secs(4));
            if want(&v) || Instant::now() > end { return v; }
            std::thread::sleep(Duration::from_millis(300));
        }
    }

    #[test]
    fn programs_that_hold_a_file_or_stand_in_a_folder_are_named() {
        let root = std::env::temp_dir().join(format!("winy-users-{}", std::process::id()));
        let deep = root.join("photos").join("2026");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("list.txt"), "x").unwrap();
        assert_eq!(of(vec![root.clone()], Duration::from_secs(4)), Vec::<String>::new());
        let shell = {
            let file = deep.join("list.txt").to_string_lossy().replace('\'', "''");
            let open = format!("$f = [IO.File]::Open('{file}', 'Open', 'Read', 'ReadWrite'); [Console]::In.ReadLine()");
            let _holder = start(Command::new("powershell").args(["-NoProfile", "-Command", &open]));
            soon(&root, |v| !v.is_empty())
        };
        assert_eq!(shell.len(), 1, "{shell:?}");
        assert!(shell[0].contains("PowerShell"), "{shell:?}");
        let cmd = {
            let _inside = start(Command::new("cmd").arg("/k").current_dir(root.join("photos")));
            soon(&root, |v| v.iter().any(|n| n.contains("Command")))
        };
        assert!(cmd.iter().any(|n| n.contains("Command")), "{cmd:?}");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
