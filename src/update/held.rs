//! What the hourly check remembers between two runs, beside Winy.exe in Program Files, where only administrators write:
//!   watch.txt     when a check last worked, how many failed in a row, whether the event log knows that updates are off,
//!                 whether the person has been told that updates fail
//!   versions.txt  `<unix seconds> <version>` per installed version: tells which one a program that still runs belongs to
//!   critical.txt  programs from before this version are closed at that time (manifest.rs, `Critical`)
//! Files and numbers only, so that it can be tested anywhere.
use std::{fs, path::Path, time::UNIX_EPOCH};

#[derive(Debug, Default, PartialEq, Eq, Clone)]
pub struct Watch {
    pub ok: u64,
    pub failures: u32,
    pub off_told: bool,
    pub stuck_told: bool,
}

impl Watch {
    pub fn read(home: &Path) -> Self {
        let text = fs::read_to_string(home.join("watch.txt")).unwrap_or_default();
        let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)).and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0);
        Self { ok: get("ok="), failures: get("failures=") as u32, off_told: get("off=") != 0, stuck_told: get("told=") != 0 }
    }

    pub fn write(&self, home: &Path) {
        let _ = fs::write(home.join("watch.txt"), format!("ok={}\nfailures={}\noff={}\ntold={}\n", self.ok, self.failures, self.off_told as u8, self.stuck_told as u8));
    }

    /// One check is over. True when the event log should hear of it: after three failures in a row, then once a day.
    pub fn ended(&mut self, worked: bool, now: u64) -> bool {
        if worked {
            (self.ok, self.failures, self.stuck_told) = (now, 0, false);
            return false;
        }
        self.failures = self.failures.saturating_add(1);
        self.failures % 24 == 3
    }

    /// The person hears of it once until updates work again: soon when there is something to do about it, else after a day,
    /// because GitHub or a network that does not answer mostly comes back by itself.
    pub fn tell_person(&self, known: bool) -> bool {
        !self.stuck_told && self.failures >= if known { 3 } else { 24 }
    }
}

/// Writes down the version of version.txt when it is a new one.
pub fn note_version(home: &Path) {
    let marker = home.join("version.txt");
    let Ok(version) = fs::read_to_string(&marker) else { return };
    let version = version.trim();
    let list = fs::read_to_string(home.join("versions.txt")).unwrap_or_default();
    if version.is_empty() || version.contains(char::is_whitespace) || list.lines().last().is_some_and(|l| l.ends_with(&format!(" {version}"))) {
        return;
    }
    let at = fs::metadata(&marker).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    let old: Vec<&str> = list.lines().collect();
    let mut text = old[old.len().saturating_sub(49)..].join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    let _ = fs::write(home.join("versions.txt"), format!("{text}{at} {version}\n"));
}

/// The version that was installed at `at`; None from before the list begins.
pub fn version_at(list: &str, at: u64) -> Option<&str> {
    list.lines().filter_map(|l| l.split_once(' ')).take_while(|(t, _)| t.parse::<u64>().is_ok_and(|t| t <= at)).last().map(|(_, v)| v)
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Deadline {
    pub version: String,
    pub due: u64,
    /// How often the person was warned.
    pub told: u32,
}

impl Deadline {
    pub fn read(home: &Path) -> Option<Self> {
        let text = fs::read_to_string(home.join("critical.txt")).ok()?;
        let mut f = text.split_whitespace();
        Some(Self { version: f.next()?.to_string(), due: f.next()?.parse().ok()?, told: f.next()?.parse().ok()? })
    }

    pub fn write(&self, home: &Path) {
        let _ = fs::write(home.join("critical.txt"), format!("{} {} {}\n", self.version, self.due, self.told));
    }

    pub fn clear(home: &Path) {
        let _ = fs::remove_file(home.join("critical.txt"));
    }

    /// Warned when it is new, and once more when less than two hours are left (the check comes once an hour).
    pub fn warn_now(&self, now: u64) -> bool {
        self.told == 0 || self.told == 1 && now < self.due && self.due - now <= 2 * 3600
    }
}

/// A critical update is in: the clock starts. One that runs already for this version goes on.
pub fn set_deadline(home: &Path, version: &str, hours: u64) {
    if Deadline::read(home).is_none_or(|d| d.version != version) {
        let now = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        Deadline { version: version.into(), due: now + hours * 3600, told: 0 }.write(home);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("winy-held-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_person_hears_once_that_updates_fail() {
        let mut w = Watch { failures: 2, ..Watch::default() };
        assert!(!w.tell_person(true));
        w.ended(false, 1);
        assert!(w.tell_person(true) && !w.tell_person(false));
        w.failures = 24;
        assert!(w.tell_person(false));
        w.stuck_told = true;
        assert!(!w.tell_person(true) && !w.tell_person(false));
        w.ended(true, 2);
        assert!(!w.stuck_told);
    }

    #[test]
    fn the_event_log_hears_of_the_third_failure_and_then_once_a_day() {
        let mut w = Watch::default();
        let told: Vec<u32> = (1..=60).filter(|_| w.ended(false, 5)).map(|n| n as u32).collect();
        assert_eq!(told, [3, 27, 51]);
        assert!(!w.ended(true, 9));
        assert_eq!(w, Watch { ok: 9, ..Watch::default() });
        let d = dir("watch");
        Watch { ok: 7, failures: 2, off_told: true, stuck_told: true }.write(&d);
        assert_eq!(Watch::read(&d), Watch { ok: 7, failures: 2, off_told: true, stuck_told: true });
        fs::write(d.join("watch.txt"), "damaged").unwrap();
        assert_eq!(Watch::read(&d), Watch::default());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn a_running_program_belongs_to_the_version_installed_before_it_started() {
        let list = "100 v0.8.1\n200 v0.8.2\n300 v0.8.3\n";
        assert_eq!([50, 100, 250, 999].map(|t| version_at(list, t)), [None, Some("v0.8.1"), Some("v0.8.2"), Some("v0.8.3")]);
        let d = dir("versions");
        for v in ["v0.8.1", "v0.8.1\r\n", "v0.8.2", ""] {
            fs::write(d.join("version.txt"), v).unwrap();
            note_version(&d);
        }
        let text = fs::read_to_string(d.join("versions.txt")).unwrap();
        assert_eq!(text.lines().map(|l| l.split_once(' ').unwrap().1).collect::<Vec<_>>(), ["v0.8.1", "v0.8.2"]);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn a_deadline_is_set_once_per_version_and_warned_of_twice() {
        let d = dir("deadline");
        set_deadline(&d, "v0.8.40", 24);
        let first = Deadline::read(&d).unwrap();
        set_deadline(&d, "v0.8.40", 48);
        assert_eq!(Deadline::read(&d).unwrap(), first, "another update does not put it off");
        let mut x = Deadline { version: "v0.8.40".into(), due: 100_000, told: 0 };
        assert!(x.warn_now(10));
        x.told = 1;
        assert!(!x.warn_now(10) && x.warn_now(95_000) && !x.warn_now(100_000));
        x.told = 2;
        assert!(!x.warn_now(95_000));
        Deadline::clear(&d);
        assert_eq!(Deadline::read(&d), None);
        let _ = fs::remove_dir_all(d);
    }
}
