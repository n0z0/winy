//! Which program a process id stands for.
use std::{collections::{HashMap, HashSet}, time::{Duration, Instant}};
use windows_sys::Win32::System::Services::*;
use winy_common::{contacts::chosen_by_person, signature};

#[derive(Clone)]
pub(super) struct Program {
    /// The file name, with the services that run in it.
    pub(super) name: String,
    /// Empty when it had ended already.
    pub(super) file: String,
    /// A browser, a mail program, a command line tool.
    pub(super) by_person: bool,
}

/// An id may stand for another program later.
const SAME: Duration = Duration::from_secs(120);

pub(super) struct Who {
    seen: HashMap<u32, (Instant, Program)>,
    browsers: HashSet<String>,
}

/// The programs that Windows offers as a browser, lower case.
fn browsers() -> HashSet<String> {
    const KEY: &str = r"SOFTWARE\Clients\StartMenuInternet";
    ["HKLM", "HKCU"].iter().flat_map(|root| {
        let key = format!(r"{root}\{KEY}");
        winy_common::reg::subkeys(&key).into_iter().filter_map(move |k| winy_common::reg::get_text(&format!(r"{key}\{k}\shell\open\command"), ""))
    })
    .map(|c| c.trim_matches('"').to_lowercase())
    .collect()
}

unsafe fn from_wide(p: *const u16) -> String {
    unsafe { String::from_utf16_lossy(std::slice::from_raw_parts(p, (0..).take_while(|&i| *p.add(i) != 0).count())) }
}

/// The services in this process: `svchost.exe` alone says nothing.
fn services(pid: u32) -> Vec<String> {
    let mut out = vec![];
    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ENUMERATE_SERVICE);
        if scm.is_null() {
            return out;
        }
        let (mut need, mut count, mut next) = (0u32, 0u32, 0u32);
        let mut buf = vec![0u64; 32 * 1024]; // the most that one call gives
        EnumServicesStatusExW(scm, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut need, &mut count, &mut next, std::ptr::null());
        for e in std::slice::from_raw_parts(buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, count as usize) {
            if e.ServiceStatusProcess.dwProcessId == pid {
                out.push(from_wide(e.lpServiceName));
            }
        }
        CloseServiceHandle(scm);
    }
    out.sort();
    out
}

impl Who {
    pub(super) fn new() -> Self {
        Self { seen: HashMap::new(), browsers: browsers() }
    }

    pub(super) fn is(&mut self, pid: u32) -> Program {
        if let Some((at, p)) = self.seen.get(&pid) {
            if at.elapsed() < SAME {
                return p.clone();
            }
        }
        if self.seen.len() > 500 {
            self.seen.retain(|_, (at, _)| at.elapsed() < SAME);
        }
        let file = winy_common::proc::exe_path(pid).unwrap_or_default();
        let mut name = file.rsplit('\\').next().unwrap_or_default().to_string();
        if name.eq_ignore_ascii_case("svchost.exe") {
            let s = services(pid);
            if !s.is_empty() {
                name = format!("{name} ({})", s.join(", "));
            }
        } else if name.is_empty() {
            name = if pid == 4 { "System".into() } else { "?".into() };
        }
        let lower = file.to_lowercase();
        let p = Program { name, by_person: chosen_by_person(&lower) || self.browsers.contains(&lower), file };
        self.seen.insert(pid, (Instant::now(), p.clone()));
        p
    }
}

/// Who signed a file, read once for as long as the bar runs. Not on the thread that takes the events.
#[derive(Default)]
pub(super) struct Signers(HashMap<String, String>);

impl Signers {
    pub(super) fn of(&mut self, file: &str) -> String {
        if file.is_empty() {
            return String::new();
        }
        self.0.entry(file.to_string()).or_insert_with(|| signature::check(file).code()).clone()
    }
}
