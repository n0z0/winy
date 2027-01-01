//! Start entries whose file does not match its signature (`common::autoruns::mismatch`): looked for after the start and when an entry
//! changes, on the thread of `watch`, with the lowest priority for processor and disk.
use super::*;
use std::{collections::{HashMap, HashSet}, os::windows::fs::MetadataExt};
use windows_sys::Win32::{Storage::FileSystem::GetDriveTypeW, System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, THREAD_MODE_BACKGROUND_END}};
use winy_common::{autoruns::{Start, mismatch::{asked, head, key, per_file, stamp}}, known};

/// Told already, one line per file. The first look tells too: what is there may be older than Winy.
const TOLD: &str = "autoruns-mismatch.txt";
/// Files that fitted, so that each start of the PC does not read them all again.
const FITS: &str = "autoruns-fits.txt";
/// An update that was writing the file just then has ended by now.
const AGAIN: Duration = Duration::from_secs(60);
const REMOTE: u32 = 4; // DRIVE_REMOTE

/// Reading it would download it. "Offline" alone does not count: everybody can put that on a file of their own (attrib +o) and would
/// be left out here. A placeholder is a reparse point too, or has the mark that only drivers can set.
fn in_cloud(attributes: u32) -> bool {
    attributes & 0x400000 != 0 || attributes & 0x1400 == 0x1400
}

struct Low;

impl Low {
    fn begin() -> Low {
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
        Low
    }
}

impl Drop for Low {
    fn drop(&mut self) {
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END) };
    }
}

/// None: not there, in the cloud or on a server.
fn stamped(file: &str) -> Option<String> {
    let letter = file.trim_start_matches(r"\\?\").chars().next()?;
    if unsafe { GetDriveTypeW(wide(&format!(r"{letter}:\")).as_ptr()) } == REMOTE {
        return None;
    }
    let m = std::fs::metadata(file).ok().filter(|m| m.is_file() && !in_cloud(m.file_attributes()))?;
    Some(stamp(file, m.file_size(), m.last_write_time()))
}

/// The entries to tell now, one per file. `whole`: `now` has everything, so files that are gone can be forgotten.
pub(super) fn look(now: &[Entry], whole: bool) -> Vec<Entry> {
    if !autoruns::warn_on() {
        return vec![]; // not remembered either: switched on again, it is told
    }
    let (dirs, old, told) = (autoruns::guarded(), known::lines(FITS), known::lines(TOLD));
    let mut fits = if whole { HashSet::new() } else { old.clone() };
    let mut odd: HashMap<String, Vec<Entry>> = HashMap::new();
    let low = Low::begin();
    for e in now.iter().filter(|e| asked(&e.file, &dirs) && !told.contains(&key(&e.file))) {
        let Some(s) = stamped(&e.file) else { continue };
        if old.contains(&s) || fits.contains(&s) {
            fits.insert(s);
        } else if let Some(v) = odd.get_mut(&s) {
            v.push(e.clone());
        } else {
            match signature::mismatch(&e.file) {
                Some(true) => _ = odd.insert(s, vec![e.clone()]),
                Some(false) => _ = fits.insert(s),
                None => {}
            }
        }
    }
    drop(low);
    if fits != old {
        known::keep(FITS, &fits);
    }
    if odd.is_empty() {
        return vec![];
    }
    std::thread::sleep(AGAIN);
    let _low = Low::begin();
    odd.retain(|s, v| stamped(&v[0].file).as_ref() == Some(s) && signature::mismatch(&v[0].file) == Some(true));
    let hits = per_file(odd.into_values().flatten().collect());
    let keys: Vec<String> = hits.iter().map(|e| key(&e.file)).collect();
    known::untold(TOLD, &keys).into_iter().map(|i| hits[i].clone()).collect()
}

pub(super) fn text(odd: &[Notice]) -> String {
    let mut out = vec![head().to_string()];
    for n in odd.iter().take(SHOWN) {
        out.extend([line(&n.name, &n.file), is_back(n).into(), Start::of_code(&n.how).1.text()].into_iter().filter(|s| !s.is_empty()));
    }
    if odd.len() > SHOWN {
        out.push(format!("+ {}", odd.len() - SHOWN));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_that_anybody_can_set_hides_nothing() {
        assert!(!in_cloud(0x20) && !in_cloud(0x1020) && !in_cloud(0x420));
        assert!(in_cloud(0x1420) && in_cloud(0x400020));
    }

    #[test]
    fn the_notice_names_the_file_and_how_it_runs() {
        let n = |name: &str, how: &str| Notice { how: how.into(), ..Notice::new(Kind::Mismatch, name, r"C:\Users\u\AppData\Roaming\Up\up.exe") };
        let t = text(&[n(r"\Vendor\Updater", "Timed 3 admin")]);
        assert_eq!(t.lines().count(), 3, "{t}");
        assert!(t.contains("Updater (up.exe)") && t.ends_with(&Start::of_code("Timed 3 admin").1.text()) && t.contains('3'), "{t}");
        assert_eq!(text(&[n("up.exe", "Run")]).lines().count(), 2);
        assert!(text(&[n("up.exe", "Run back")]).ends_with(autoruns::gone::back_text()));
        let many = text(&vec![n("a", "Run"); 5]);
        assert!(many.lines().count() == 5 && many.ends_with("+ 2"), "{many}");
    }
}
