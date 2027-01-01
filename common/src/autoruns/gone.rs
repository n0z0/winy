//! What started by itself and is not there any more. The bar keeps that list; in Settings a person says for which of them they want to
//! know when it is back. Only then: an update takes its entry out and puts it in again all the time.
use super::{Entry, Source, id, PLAIN, TASKS};
use crate::{known, notices::Notice};
use std::collections::HashSet;

/// Known, and not there at the last look. Written by the bar.
const GONE: &str = "autoruns-gone.txt";
/// To be told once when it is there again. Written by Settings; the bar takes off what it told.
const WANTED: &str = "autoruns-wanted.txt";
/// At the end of a notice's `how`.
pub const BACK: &str = " back";

pub fn is_task(id: &str) -> bool {
    id.starts_with("Task|") || id.starts_with("Timed|")
}

/// The same task with another kind of trigger: that one is not gone.
fn twin(id: &str) -> Option<String> {
    id.strip_prefix("Task|").map(|r| format!("Timed|{r}")).or_else(|| id.strip_prefix("Timed|").map(|r| format!("Task|{r}")))
}

/// `plain`, `tasks`: what this look has read in full. The other half stays as it was.
fn away(old: &HashSet<String>, known: HashSet<String>, now: &HashSet<String>, plain: bool, tasks: bool) -> Vec<String> {
    let there = |i: &String| now.contains(i) || twin(i).is_some_and(|t| now.contains(&t));
    known.into_iter().filter(|i| if if is_task(i) { tasks } else { plain } { !there(i) } else { old.contains(i) }).collect()
}

/// For the bar, after each look.
pub fn note(now: &[Entry], plain: bool, tasks: bool) {
    let seen = known::lines(TASKS).into_iter().chain(known::lines(PLAIN)).collect();
    known::replace(GONE, away(&known::lines(GONE), seen, &now.iter().map(id).collect(), plain, tasks));
}

/// What is there again and was asked for. It is told once.
pub fn returned(now: &[Entry]) -> Vec<Entry> {
    if known::lines(WANTED).is_empty() {
        return vec![];
    }
    let ids: Vec<String> = now.iter().map(id).collect();
    let twins: Vec<String> = ids.iter().map(|i| twin(i).unwrap_or_default()).collect();
    let got: std::collections::BTreeSet<usize> = [ids, twins].iter().flat_map(|v| known::take(WANTED, v)).collect();
    got.into_iter().map(|i| now[i].clone()).collect()
}

pub fn back_text() -> &'static str {
    crate::t!("Оно вернулось", "It is back", ja: "戻ってきました", pt: "Voltou", zh: "它又回来了", es: "Ha vuelto", de: "Es ist wieder da", fr: "C’est revenu", tr: "Geri geldi", tw: "它又回來了", ko: "다시 나타났습니다", uk: "Воно повернулося", id: "Muncul lagi")
}

/// What is gone, and whether somebody wants to know when it is back. Not what Winy switched off: that is watched anyway.
pub fn list() -> Vec<(String, bool)> {
    let (wanted, off) = (known::lines(WANTED), super::switched_off());
    let off: HashSet<String> = off.into_iter().map(|t| super::fold(&t.0)).collect();
    let mut out: Vec<(String, bool)> = known::lines(GONE).into_iter().filter(|i| !(is_task(i) && off.contains(name(i)))).map(|i| (i.clone(), wanted.contains(&i))).collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| name(&a.0).cmp(name(&b.0))));
    out
}

/// The entry of a notice, when it is gone.
pub fn of_notice(n: &Notice) -> Option<String> {
    find(known::lines(GONE), n)
}

fn find(gone: HashSet<String>, n: &Notice) -> Option<String> {
    let source = super::Start::of_code(&n.how).0;
    let source = [Source::Run, Source::Once, Source::Folder, Source::Logon, Source::Service, Source::Task, Source::Timed].into_iter().find(|s| format!("{s:?}") == source)?;
    let e = Entry { source, name: n.name.clone(), command: n.command.clone(), file: String::new(), last: String::new(), start: Default::default() };
    let id = id(&e);
    gone.into_iter().find(|g| g.replace('\t', " ") == id) // a notice has no tabs
}

/// The name in an id: small letters, `#` for a number.
pub fn name(id: &str) -> &str {
    id.split('|').nth(1).unwrap_or(id)
}

pub fn wanted(id: &str) -> bool {
    known::lines(WANTED).contains(id)
}

pub fn want(id: &str, on: bool) -> bool {
    known::set(WANTED, id, on)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(v: &[&str]) -> HashSet<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn only_what_was_looked_for_can_be_gone() {
        let known = || set(&[r"Timed|\up|c", r"Task|\in|c", "Run|a|c", "Service|s|c"]);
        let now = set(&[r"Timed|\in|c", "Run|a|c"]);
        let got = |old: &[&str], plain, tasks| away(&set(old), known(), &now, plain, tasks).into_iter().collect::<HashSet<_>>();
        assert_eq!(got(&[], true, true), set(&[r"Timed|\up|c", "Service|s|c"]), "a task with another trigger is there");
        assert_eq!(got(&[r"Timed|\up|c"], true, false), set(&[r"Timed|\up|c", "Service|s|c"]), "tasks were not read: as it was");
        assert_eq!(got(&["Service|s|c", "Run|old|c"], false, true), set(&[r"Timed|\up|c", "Service|s|c"]), "what is not known any more goes");
        assert_eq!(got(&[], false, false), set(&[]));
    }

    #[test]
    fn a_notice_finds_its_entry() {
        let n = Notice { how: "Timed 3 admin".into(), command: r"C:\V2\up.exe  /x".into(), ..Notice::new(crate::notices::Kind::Autorun, r"\Up 12", r"C:\V2\up.exe") };
        let id = "Timed|\\up #|c:\\v#\\up.exe\t/x";
        assert_eq!(find(set(&["Run|a|b", "Timed|\\up #|c:\\v#\\up.exe  /x"]), &n).as_deref(), Some("Timed|\\up #|c:\\v#\\up.exe  /x"));
        assert!(find(set(&[id]), &n).is_none() && find(set(&[id]), &Notice { how: "Run".into(), ..n.clone() }).is_none());
        assert_eq!(find(set(&[id]), &Notice { command: "C:\\V2\\up.exe /x".into(), ..n }).as_deref(), Some(id), "a tab is a space there");
        assert_eq!(name(id), r"\up #");
    }
}
