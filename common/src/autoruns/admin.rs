//! Tasks that Windows shows only to an administrator. The bar has those rights and keeps a list for Settings, which has not. Without the
//! arguments: Windows hides them from the programs of this account for a reason, and some have a password there.
use super::{Entry, Source, Start, State, command::is_tool};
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

/// The program alone, as `file_of_pc` takes it: a class id stays, a file is in quotes with its %names%. A task's file is in quotes
/// when it has a space. Without them only the first word can be it: to look for an ".exe" further on finds parts of the arguments.
fn without_arguments(command: &str) -> String {
    let file = match command.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next(),
        None if command.starts_with('{') => return command.into(),
        None => command.split_whitespace().next(),
    };
    format!("\"{}\"", file.unwrap_or(""))
}

/// name, how it starts, the program, its file, the mark.
fn line(e: &Entry, mark: Mark) -> String {
    let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ");
    let mark = MARKS.iter().find(|m| m.0 == mark).map_or("", |m| m.1);
    [&clean(&e.name), &e.how(), &clean(&without_arguments(&e.command)), &clean(&e.file), mark].join("\t")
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
        for (task, file) in [(r"C:\S\b.vbs /pass:secret /server:nas.contoso.com", r"C:\S\b.vbs"), (r"C:\App\up -p secret -h a\b.exe", r"C:\App\up"), ("cmd /c x", "cmd")] {
            assert_eq!(without_arguments(task), format!("\"{file}\""));
        }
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
            return keep(&own);
        }
        let got = unseen(&own, &[]);
        println!("{} that this account sees, {} that it does not", own.len(), got.len());
        assert!(!own.iter().any(closed), "this account may read it");
        let (e, mark) = got.iter().find(|x| closed(&x.0)).expect("the task is missing");
        assert_eq!((*mark, e.start), (Mark::Tool, Start { every: 3, admin: true }));
        assert!(e.file.to_lowercase().ends_with(r"\cmd.exe") && !e.command.contains("secret"), "{e:?}");
        assert!(!got.iter().any(|x| own.iter().any(|o| o.name.eq_ignore_ascii_case(&x.0.name))), "twice in the list");
    }
}
