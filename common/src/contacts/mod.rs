//! Which program contacted which address, and how much it sent: Windows itself and everybody else, signed or not. The bar writes
//! the list (`%APPDATA%\Winy\contacts.txt`, one line each, tabs between the fields), Settings shows it. Names and amounts only,
//! never what was sent. It never leaves this PC.
use crate::{as_user, known};
use std::{collections::HashMap, path::PathBuf};

mod purpose;
pub use purpose::{Purpose, chosen_by_person, local_ip, local_name, purpose};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Contact {
    /// "svchost.exe (DiagTrack)": the services that run in it say more than the name.
    pub program: String,
    pub file: String,
    /// Who signed it, as `signature::Trust::code` writes it. That says who made it, not what it does.
    pub by: String,
    /// The name it asked for; empty for addresses it used without asking for a name.
    pub to: String,
    /// Local time: `2026-12-27 08:31`.
    pub first: String,
    pub last: String,
    pub times: u64,
    pub sent: u64,
    /// The name led somewhere at least once: false means that something blocks it.
    pub reached: bool,
}

/// Older ones go.
const KEEP: usize = 600;
const OFF: &str = "no-contacts.txt";

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("Winy").join("contacts.txt"))
}

impl Contact {
    fn line(&self) -> String {
        let f = [&self.program, &self.file, &self.by, &self.to, &self.first, &self.last].map(|s| s.replace(['\t', '\r', '\n'], " ")).join("\t");
        format!("{f}\t{}\t{}\t{}", self.times, self.sent, u8::from(self.reached))
    }

    fn parse(line: &str) -> Option<Self> {
        let f: Vec<&str> = line.split('\t').collect();
        let [program, file, by, to, first, last, times, sent, reached] = f[..] else { return None };
        let s = String::from;
        Some(Self { program: s(program), file: s(file), by: s(by), to: s(to), first: s(first), last: s(last), times: times.parse().ok()?, sent: sent.parse().ok()?, reached: reached == "1" })
    }
}

fn tells(c: &Contact) -> bool {
    c.reached && purpose(&c.to) == Purpose::Usage
}

/// The list with what is new in it, and the programs that now got usage data out for the first time.
fn merge(old: &str, new: Vec<Contact>, now: &str) -> (Vec<Contact>, Vec<Contact>) {
    let mut all: Vec<Contact> = old.lines().filter_map(Contact::parse).collect();
    let told: std::collections::HashSet<String> = all.iter().filter(|c| tells(c)).map(|c| c.program.clone()).collect();
    let mut at: HashMap<(String, String), usize> = all.iter().enumerate().map(|(i, c)| ((c.program.clone(), c.to.clone()), i)).collect();
    let mut first: Vec<Contact> = vec![];
    for n in new {
        if tells(&n) && !told.contains(&n.program) && first.iter().all(|f| f.program != n.program) {
            first.push(n.clone());
        }
        match at.get(&(n.program.clone(), n.to.clone())) {
            Some(&i) => {
                let c = &mut all[i];
                (c.times, c.sent, c.reached, c.last) = (c.times + n.times, c.sent + n.sent, c.reached || n.reached, now.into());
                (c.file, c.by) = (n.file, n.by);
            }
            None => {
                at.insert((n.program.clone(), n.to.clone()), all.len());
                all.push(Contact { first: now.into(), last: now.into(), ..n });
            }
        }
    }
    if all.len() > KEEP {
        all.sort_by(|a, b| b.last.cmp(&a.last));
        all.truncate(KEEP);
    }
    (all, first)
}

/// Adds to the list. Gives back the programs that got usage data out for the first time.
pub fn add(new: Vec<Contact>) -> Vec<Contact> {
    let Some(p) = file().filter(|_| !new.is_empty()) else { return vec![] };
    let old = as_user::as_the_user(|| std::fs::read_to_string(&p)).unwrap_or_default();
    let (all, first) = merge(&old, new, &crate::notices::local(0));
    let _ = as_user::write(&p, all.iter().map(|c| c.line() + "\n").collect::<String>());
    first
}

pub fn all() -> Vec<Contact> {
    let text = file().and_then(|p| as_user::as_the_user(|| std::fs::read_to_string(p)).ok()).unwrap_or_default();
    text.lines().filter_map(Contact::parse).collect()
}

pub fn clear() {
    if let Some(p) = file() {
        let _ = as_user::remove(&p);
    }
}

/// Whether the bar keeps the list.
pub fn on() -> bool {
    known::on(OFF)
}

pub fn set_on(on: bool) -> bool {
    let done = known::set_on(OFF, on);
    crate::notices::tell(); // the bar starts or stops
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(program: &str, to: &str, reached: bool) -> Contact {
        Contact { program: program.into(), file: r"C:\x.exe".into(), by: "+Microsoft Windows".into(), to: to.into(), times: 1, sent: 10, reached, ..Contact::default() }
    }

    fn text(v: &[Contact]) -> String {
        v.iter().map(|c| c.line() + "\n").collect()
    }

    #[test]
    fn the_same_address_adds_up_and_survives_damage() {
        let (one, _) = merge("damaged\n\t\t\n", vec![c("a", "x.com", false), c("a", "x.com", true), c("b", "x.com", false)], "2026-12-27 08:00");
        assert_eq!(one.len(), 2);
        let (two, _) = merge(&text(&one), vec![c("a", "x.com", false)], "2026-12-28 09:00");
        assert_eq!((two[0].times, two[0].sent, two[0].reached), (3, 30, true));
        assert_eq!((two[0].first.as_str(), two[0].last.as_str()), ("2026-12-27 08:00", "2026-12-28 09:00"));
        assert_eq!((two[1].reached, two[1].last.as_str()), (false, "2026-12-27 08:00"));
    }

    #[test]
    fn usage_data_that_got_out_is_told_once_for_each_program() {
        let v10 = "v10.events.data.microsoft.com";
        let (all, first) = merge("", vec![c("svchost.exe (DiagTrack)", v10, false), c("b", "www.example.com", true)], "1");
        assert!(first.is_empty(), "blocked, or not usage data");
        let (all, first) = merge(&text(&all), vec![c("svchost.exe (DiagTrack)", v10, true), c("svchost.exe (DiagTrack)", "v20.events.data.microsoft.com", true)], "2");
        assert_eq!(first.len(), 1, "a valid signature of Microsoft changes nothing");
        assert!(merge(&text(&all), vec![c("svchost.exe (DiagTrack)", "self.events.data.microsoft.com", true)], "3").1.is_empty());
    }

    #[test]
    fn the_oldest_make_room() {
        let many: Vec<Contact> = (0..KEEP).map(|i| c("a", &format!("{i}.com"), true)).collect();
        let (all, _) = merge("", many, "2026-12-27 08:00");
        let (all, _) = merge(&text(&all), vec![c("a", "new.com", true)], "2026-12-28 08:00");
        assert_eq!((all.len(), all[0].to.as_str()), (KEEP, "new.com"));
    }
}
