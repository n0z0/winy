//! What started by itself and is not there any more. The bar keeps that list; in Settings a person says for which of them they want to
//! know when it is back. Only then: an update takes its entry out and puts it in again all the time.
use super::{Entry, Source, id, PLAIN, TASKS};
use crate::{known, notices::Notice};
use std::collections::{BTreeSet, HashSet};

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

/// The source and the name of an id, without the command.
fn head(id: &str) -> &str {
    id.match_indices('|').nth(1).map_or(id, |m| &id[..m.0])
}

/// What starts now. An entry with another command than before is still there: updates change theirs. Only what Windows starts for the
/// sign-in itself has several commands under one name.
struct Now {
    ids: HashSet<String>,
    heads: HashSet<String>,
}

impl Now {
    fn of(ids: impl Iterator<Item = String>) -> Now {
        let ids: HashSet<String> = ids.collect();
        Now { heads: ids.iter().filter(|i| !i.starts_with("Logon|")).map(|i| head(i).into()).collect(), ids }
    }

    fn has(&self, id: &str) -> bool {
        let one = |i: &str| self.ids.contains(i) || self.heads.contains(head(i));
        one(id) || twin(id).is_some_and(|t| one(&t))
    }
}

/// `plain`, `tasks`: what this look has read in full. Of the other half nothing new can be gone.
fn away(old: &HashSet<String>, known: HashSet<String>, now: &Now, plain: bool, tasks: bool) -> Vec<String> {
    known.into_iter().filter(|i| !now.has(i) && (if is_task(i) { tasks } else { plain } || old.contains(i))).collect()
}

/// Which of the entries `ids` somebody waits for, and what is left to wait for. Each wish is for one entry.
fn back(wanted: &HashSet<String>, ids: &[String]) -> (BTreeSet<usize>, HashSet<String>) {
    let (mut got, mut rest) = (BTreeSet::new(), HashSet::new());
    for w in wanted {
        let at = ids.iter().position(|i| i == w).or_else(|| ids.iter().position(|i| Now::of([i.clone()].into_iter()).has(w)));
        match at {
            Some(i) => _ = got.insert(i),
            None => _ = rest.insert(w.clone()),
        }
    }
    (got, rest)
}

/// For the bar, after each look.
pub fn note(now: &[Entry], plain: bool, tasks: bool) {
    let seen = known::lines(TASKS).into_iter().chain(known::lines(PLAIN)).collect();
    known::replace(GONE, away(&known::lines(GONE), seen, &Now::of(now.iter().map(id)), plain, tasks));
}

/// What is there again and was asked for. It is told once.
pub fn returned(now: &[Entry]) -> Vec<Entry> {
    let wanted = known::lines(WANTED);
    if wanted.is_empty() {
        return vec![];
    }
    let (got, rest) = back(&wanted, &now.iter().map(id).collect::<Vec<_>>());
    if got.is_empty() || !known::keep(WANTED, &rest) {
        return vec![]; // else the same came with every look
    }
    got.into_iter().map(|i| now[i].clone()).collect()
}

pub fn back_text() -> &'static str {
    crate::t!("Оно вернулось", "It is back", ja: "戻ってきました", pt: "Voltou", zh: "它又回来了", es: "Ha vuelto", de: "Es ist wieder da", fr: "C’est revenu", tr: "Geri geldi", tw: "它又回來了", ko: "다시 나타났습니다", uk: "Воно повернулося", id: "Muncul lagi")
}

/// What is gone, and whether somebody wants to know when it is back. Not what is in `now`: the bar is not told of every change. And
/// not what Winy switched off: that is watched anyway.
pub fn list<'a>(now: impl Iterator<Item = &'a Entry>) -> Vec<(String, bool)> {
    let now = Now::of(now.map(id));
    let (wanted, off) = (known::lines(WANTED), super::switched_off());
    let off: HashSet<String> = off.into_iter().map(|t| super::fold(&t.0)).collect();
    let mut out: Vec<(String, bool)> = known::lines(GONE).into_iter().filter(|i| !now.has(i) && !(is_task(i) && off.contains(name(i)))).map(|i| (i.clone(), wanted.contains(&i))).collect();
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

    fn now(v: &[&str]) -> Now {
        Now::of(v.iter().map(|s| s.to_string()))
    }

    #[test]
    fn only_what_was_looked_for_can_be_gone() {
        let known = || set(&[r"Timed|\up|c", r"Task|\in|c", "Run|a|c", "Service|s|c"]);
        let now = now(&[r"Timed|\in|c", "Run|a|c"]);
        let got = |old: &[&str], plain, tasks| away(&set(old), known(), &now, plain, tasks).into_iter().collect::<HashSet<_>>();
        assert_eq!(got(&[], true, true), set(&[r"Timed|\up|c", "Service|s|c"]), "a task with another trigger is there");
        assert_eq!(got(&[r"Timed|\up|c"], true, false), set(&[r"Timed|\up|c", "Service|s|c"]), "tasks were not read: as it was");
        assert_eq!(got(&["Service|s|c", "Run|old|c"], false, true), set(&[r"Timed|\up|c", "Service|s|c"]), "what is not known any more goes");
        assert_eq!(got(&[], false, false), set(&[]));
        assert_eq!(got(&[r"Task|\in|c"], true, false), set(&["Service|s|c"]), "a bar without rights sees that it is there");
    }

    #[test]
    fn another_command_is_the_same_entry() {
        let now = now(&["Run|app|c:\\app.exe --new", "Logon|userinit|c:\\a.exe"]);
        assert!(now.has("Run|app|c:\\app.exe --old") && !now.has("Once|app|c:\\app.exe --old") && !now.has("Run|ap|c:\\app.exe --new"));
        assert!(now.has("Logon|userinit|c:\\a.exe") && !now.has("Logon|userinit|c:\\b.exe"), "several under one name");
    }

    #[test]
    fn what_is_asked_for_is_told_once() {
        let ids = ["Run|a|x", r"Timed|\up|new", r"Timed|\up|b", "Logon|shell|e"].map(String::from);
        let (got, rest) = back(&set(&[r"Task|\up|old", "Run|gone|x", "Logon|shell|f", "Run|a|x"]), &ids);
        assert_eq!((got, rest), ([0, 1].into(), set(&["Run|gone|x", "Logon|shell|f"])));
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
