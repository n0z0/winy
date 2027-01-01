//! Tasks that Windows shows only to an administrator. The bar has those rights and keeps a list for Settings, which has not. Without the
//! arguments: Windows hides them from the programs of this account for a reason, and some have a password there.
use super::{Entry, Source, Start, State, closed::without_arguments, command::is_tool};
use crate::{bait::encoded, known};
use std::collections::HashSet;

const LIST: &str = "autoruns-admin.txt";

/// What only the arguments tell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    None,
    /// The file is a tool that runs what they say.
    Tool,
    /// And they hide what that is.
    Disguised,
}

const MARKS: [(Mark, &str); 3] = [(Mark::None, ""), (Mark::Tool, "tool"), (Mark::Disguised, "disguised")];

/// name, how it starts, the program, its file, the mark.
fn line(e: &Entry, mark: Mark) -> String {
    let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ");
    let mark = MARKS.iter().find(|m| m.0 == mark).map_or("", |m| m.1);
    let (program, file) = without_arguments(&e.command, &e.file);
    [&clean(&e.name), &e.how(), &clean(&program), &clean(&file), mark].join("\t")
}

fn parse(line: &str) -> Option<(Entry, Mark)> {
    let [name, how, command, file, mark] = line.split('\t').collect::<Vec<_>>()[..] else { return None };
    let (source, start) = Start::of_code(how);
    let source = [Source::Task, Source::Timed].into_iter().find(|s| format!("{s:?}") == source)?;
    let mark = MARKS.iter().find(|m| m.1 == mark)?.0;
    Some((Entry { source, name: name.into(), command: command.into(), file: file.into(), last: String::new(), start }, mark))
}

/// For the bar, after a look at the tasks. With the rights of an ordinary account it sees no more than Settings does.
pub fn keep(tasks: &[Entry]) {
    if !crate::proc::elevated() {
        known::replace(LIST, []);
    } else if !tasks.is_empty() {
        let windir = crate::launch::windows_dir();
        let mark = |e: &Entry| match encoded(&e.command) {
            Some(_) => Mark::Disguised,
            None if is_tool(&e.command, &e.file, &windir) => Mark::Tool,
            None => Mark::None,
        };
        known::replace(LIST, tasks.iter().map(|e| line(e, mark(e))));
    }
}

/// The tasks of the bar's list that Settings may not read. Every program of this account can write that list, so Windows is asked about
/// each name: one that can be read is in the own list already, and one that is not there is old or invented.
pub fn unseen(own: &[Entry], off: &[String]) -> Vec<(Entry, Mark)> {
    let list = known::lines(LIST).iter().take(2000).filter_map(|l| parse(l)).collect();
    pick(list, own, off, &super::task_state)
}

/// The bar has looked with administrator rights.
pub fn listed() -> bool {
    !known::lines(LIST).is_empty()
}

pub fn written() -> Option<std::time::SystemTime> {
    known::written(LIST)
}

fn pick(list: Vec<(Entry, Mark)>, own: &[Entry], off: &[String], state: &dyn Fn(&str) -> State) -> Vec<(Entry, Mark)> {
    let seen: HashSet<String> = own.iter().map(|e| &e.name).chain(off).map(|n| n.to_lowercase()).collect();
    let mut asked = std::collections::HashMap::new();
    let mut hidden = |name: &str| *asked.entry(name.to_lowercase()).or_insert_with(|| state(name) == State::Hidden);
    let mut out: Vec<(Entry, Mark)> = list.into_iter().filter(|e| !seen.contains(&e.0.name.to_lowercase()) && hidden(&e.0.name)).collect();
    out.sort_by(|a, b| a.0.name.to_lowercase().cmp(&b.0.name.to_lowercase()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(name: &str, command: &str) -> Entry {
        Entry { source: Source::Timed, name: name.into(), command: command.into(), file: r"C:\a b\x.exe".into(), last: "2026-12-30 08:00".into(), start: Start { every: 3, admin: true } }
    }

    #[test]
    fn a_task_goes_to_settings_without_its_arguments() {
        let task = e("\\Sync\tnow", "\"%AppData%\\a b\\x.exe\" -u me -p secret");
        let text = line(&task, Mark::Tool);
        assert!(!text.contains("secret") && !text.contains("2026"), "{text}");
        let (back, mark) = parse(&text).unwrap();
        assert_eq!((back.name.as_str(), back.command.as_str(), back.file.as_str(), mark), ("\\Sync now", "\"%AppData%\\a b\\x.exe\"", r"C:\a b\x.exe", Mark::Tool));
        assert_eq!((back.source, back.start), (task.source, task.start));
        let inside = Entry { file: r"C:\App\up.exe -p secret".into(), ..e(r"\b", r#""C:\App\up.exe -p secret""#) };
        assert_eq!(line(&inside, Mark::None), "\\b\tTimed 3 admin\t\"C:\\App\\up.exe\"\tC:\\App\\up.exe\t", "where the program stands");
        let id = "{0358B920-0AC7-461F-98F4-58E32CD89148}";
        assert_eq!(parse(&line(&e(r"\c", id), Mark::Disguised)).map(|x| (x.0.command, x.1)), Some((id.into(), Mark::Disguised)));
        for bad in ["", "a\tTimed\tb\tc", "a\tRun\tb\tc\t", "a\tTimed\tb\tc\tfine", "a\tTimed\tb\tc\t\t"] {
            assert!(parse(bad).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn only_what_windows_hides_is_taken_from_the_list() {
        let list = [r"\own", r"\hidden", r"\HIDDEN", r"\gone", r"\on", r"\off here"].map(|n| (e(n, "x"), Mark::None)).to_vec();
        let asked = std::cell::Cell::new(0);
        let state = |n: &str| {
            asked.set(asked.get() + 1);
            match n.to_lowercase().as_str() {
                r"\gone" => State::Gone,
                r"\on" => State::On,
                _ => State::Hidden,
            }
        };
        let got = pick(list, &[e(r"\OWN", "x")], &[r"\Off here".into()], &state);
        assert_eq!(got.iter().map(|x| x.0.name.as_str()).collect::<Vec<_>>(), [r"\hidden", r"\HIDDEN"], "two actions of one task");
        assert_eq!(asked.get(), 3, "once per task");
    }

    /// For scripts/test-live.ps1: run as administrator and then as a standard account, both with the same %APPDATA%.
    #[test]
    #[ignore = "needs two accounts"]
    fn live_what_one_account_may_not_see() {
        let own = super::super::tasks().unwrap();
        let closed = |e: &Entry| e.name.eq_ignore_ascii_case(r"\winy-live\closed");
        if crate::proc::elevated() {
            assert!(own.iter().any(closed));
            let hidden: HashSet<String> = own.iter().filter(|e| super::super::closed::hidden(&e.name) == Some(true)).map(|e| e.name.clone()).collect();
            println!("{} of {} are closed", hidden.len(), own.len());
            assert!(hidden.iter().any(|n| n.ends_with(r"\closed")) && hidden.len() < own.len());
            known::replace("live-hidden.txt", hidden);
            return keep(&own);
        }
        let got = unseen(&own, &[]);
        println!("{} that this account sees, {} that it does not", own.len(), got.len());
        assert!(!own.iter().any(closed), "this account may read it");
        // what the bar told is true for another account too, but for the few tasks that only the first one may read
        let said = known::lines("live-hidden.txt");
        let names: HashSet<String> = known::lines(LIST).iter().filter_map(|l| Some(parse(l)?.0.name)).collect();
        let (mut open, mut shut) = (vec![], vec![]);
        for n in &names {
            match (super::super::task_state(n) == State::Hidden, said.contains(n)) {
                (true, false) => open.push(n),
                (false, true) => shut.push(n),
                _ => {}
            }
        }
        println!("hidden here and not there: {open:?}, there and not here: {shut:?}");
        assert!(open.len() * 10 < names.len(), "{} of {}", open.len(), names.len());
        let (e, mark) = got.iter().find(|x| closed(&x.0)).expect("the task is missing");
        assert_eq!((*mark, e.start), (Mark::Tool, Start { every: 3, admin: true }));
        assert!(e.file.to_lowercase().ends_with(r"\cmd.exe") && !e.command.contains("secret"), "{e:?}");
        assert!(!got.iter().any(|x| own.iter().any(|o| o.name.eq_ignore_ascii_case(&x.0.name))), "twice in the list");
    }
}
