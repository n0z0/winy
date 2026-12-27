//! Office documents stay out of pages on the internet: a browser asks Winy before a page gets a file, and Winy says no to a file
//! from an office folder (`lend::folders`) or a copy of one, except on the sites of the office. All of it happens on this PC: nothing
//! is sent, and nothing about a file is kept.
//!
//! The browser asks over a named pipe that only an administrator can make (`ProtectedPrefix\Administrators`), so no other program
//! can answer in Winy's place. The bar makes it, as it runs with those rights. When nobody answers the browser warns and lets the person choose.
pub mod copy;
pub mod firefox;
pub mod rule;
pub mod wire;
use crate::lend;
use std::{path::Path, ptr::null_mut, sync::Arc};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW, SECURITY_ATTRIBUTES},
    Storage::FileSystem::{PIPE_ACCESS_DUPLEX, ReadFile, WriteFile},
    System::Pipes::*,
};

pub const PIPE: &str = "winy_office";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Allow,
    /// It could not be looked at: the browser warns, the person decides.
    Unsure,
    Refuse,
}

/// Only a file on a drive of this PC is opened: a name on another computer would send that one the rights of the bar.
fn on_a_drive(path: &str) -> bool {
    let b = path.strip_prefix(r"\\?\").unwrap_or(path).as_bytes();
    b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/')
}

pub fn decide(r: &wire::Request, folders: &[String], sites: &[String]) -> Verdict {
    let Some(path) = r.path.as_deref() else { return Verdict::Allow };
    if folders.is_empty() || rule::allowed(&r.url, sites) || rule::host(&r.url).is_none() || !on_a_drive(path) {
        return Verdict::Allow;
    }
    // a short name, a link or a drive letter of its own can lead to the folder too
    let real = std::fs::canonicalize(path).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    if rule::from_office(path, folders) || (!real.is_empty() && rule::from_office(&real, folders)) {
        return Verdict::Refuse;
    }
    match copy::of(Path::new(path), folders) {
        copy::Found::Copy => Verdict::Refuse,
        copy::Found::No => Verdict::Allow,
        copy::Found::Unsure => Verdict::Unsure,
    }
}

struct Pipe(HANDLE);
unsafe impl Send for Pipe {}
impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn make() -> Option<Pipe> {
    let name = wide(&format!(r"\\.\pipe\ProtectedPrefix\Administrators\{PIPE}"));
    // who is signed in may ask; only administrators and the system may answer
    let sddl = wide("D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)");
    let mut sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: null_mut(), bInheritHandle: 0 };
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut sa.lpSecurityDescriptor, null_mut()) == 0 {
            return None;
        }
        let h = CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_DUPLEX, PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES, 4096, 4096, 0, &sa);
        LocalFree(sa.lpSecurityDescriptor);
        (h != INVALID_HANDLE_VALUE).then_some(Pipe(h))
    }
}

/// One message; None when the browser has gone, or says far too much.
fn message(p: &Pipe) -> Option<Vec<u8>> {
    const MOST: usize = 1 << 20;
    let (mut all, mut part) = (vec![], [0u8; 4096]);
    loop {
        let mut n = 0;
        let whole = unsafe { ReadFile(p.0, part.as_mut_ptr(), part.len() as u32, &mut n, null_mut()) } != 0;
        all.extend_from_slice(&part[..n as usize]);
        if whole {
            return Some(all).filter(|a| !a.is_empty());
        }
        if unsafe { GetLastError() } != ERROR_MORE_DATA || all.len() > MOST {
            return None;
        }
    }
}

type Said = Arc<dyn Fn(&wire::Request, Verdict) + Send + Sync>;

fn talk(p: &Pipe, said: &Said) {
    while let Some(m) = message(p) {
        let Some(r) = wire::read(&m) else { continue };
        // a file that cannot be judged must not end the talk: the browser would warn about every later one
        let v = std::panic::catch_unwind(|| decide(&r, &lend::folders(), &lend::sites())).unwrap_or(Verdict::Unsure);
        let a = wire::answer(&r, v);
        let mut n = 0;
        if unsafe { WriteFile(p.0, a.as_ptr(), a.len() as u32, &mut n, null_mut()) } == 0 {
            return;
        }
        if v != Verdict::Allow {
            said(&r, v);
        }
    }
}

/// Answers the browsers for as long as the program runs: a thread that waits, and one for each connection. `said` hears of the files
/// that were not let through. False: this program has not the rights to make the pipe.
pub fn serve(said: impl Fn(&wire::Request, Verdict) + Send + Sync + 'static) -> bool {
    const STACK: usize = 256 * 1024;
    let said: Said = Arc::new(said);
    let Some(mut free) = make() else { return false };
    let wait = move || loop {
        let come = unsafe { ConnectNamedPipe(free.0, null_mut()) } != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
        let Some(next) = make() else { return };
        let mine = std::mem::replace(&mut free, next);
        if come {
            let said = said.clone();
            let _ = std::thread::Builder::new().stack_size(STACK).spawn(move || talk(&mine, &said));
        } else {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    };
    std::thread::Builder::new().stack_size(STACK).spawn(wait).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_gets_which_file() {
        let folders = [r"Q:\Kantor".to_string()];
        let sites = ["kantor.co.id".to_string()];
        let ask = |path: Option<&str>, url: &str| wire::Request { path: path.map(String::from), url: url.into(), ..Default::default() };
        let doc = Some(r"Q:\Kantor\a.pdf");
        for (r, f, v) in [
            (ask(doc, "https://www.scribd.com/upload"), &folders[..], Verdict::Refuse),
            (ask(doc, "https://drive.kantor.co.id/"), &folders, Verdict::Allow),
            (ask(doc, "file:///C:/page.html"), &folders, Verdict::Allow),
            (ask(doc, "https://www.scribd.com/upload"), &[], Verdict::Allow),
            (ask(None, "https://www.scribd.com/upload"), &folders, Verdict::Allow),
            (ask(Some(r"\\server\share\a.pdf"), "https://www.scribd.com/"), &folders, Verdict::Allow),
            (ask(Some(r"Q:\Foto\a.jpg"), "https://www.scribd.com/"), &folders, Verdict::Unsure), // it is not there
        ] {
            assert_eq!(decide(&r, f, &sites), v, "{r:?}");
        }
    }
}
