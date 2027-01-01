//! Everything that starts without the user: Run and RunOnce keys, Startup folders, the sign-in programs of Windows itself,
//! services and scheduled tasks. Windows' and Winy's own are listed like any other. Nothing is changed here, except by `set_task`.
//! Limits the Settings page tells: drivers, browser add-ons and what hides from Windows are not in the list. Without admin rights
//! Windows leaves out some tasks: `admin` has them from the bar.
use crate::known;

pub mod admin;
pub mod closed;
mod command;
pub mod gone;
pub mod mismatch;
mod sources;
mod start;
mod tasks;

pub use command::{is_tool, names_a_tool, resolve, runs_something_else};
pub use sources::{folders, guarded, plain, run_keys, service_starts};
pub use start::Start;
pub use tasks::{BACK, State, TASKS_OFF, back_line, file_of_pc, set_task, switched_off, task, task_parts, task_state, tasks, watched};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Run,
    /// Once, at the next sign-in.
    Once,
    Folder,
    /// A program Windows starts for the sign-in itself (Winlogon, policies).
    Logon,
    Service,
    /// A task at sign-in or at the start of the PC.
    Task,
    /// A task at a time or on an event.
    Timed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub source: Source,
    pub name: String,
    pub command: String,
    /// The file that runs, as a full path; empty when it cannot be told.
    pub file: String,
    /// When a task last ran, in local time; empty when unknown.
    pub last: String,
    pub start: Start,
}

impl Entry {
    /// For a notice: the source, and for a task how often and with which rights.
    pub fn how(&self) -> String {
        self.start.code(&format!("{:?}", self.source))
    }
}

/// How an entry is remembered.
fn id(e: &Entry) -> String {
    closed::short(format!("{:?}|{}", e.source, fold(&format!("{}|{}", e.name, e.command))))
}

/// Numbers and ids in braces do not count: updaters and per-user tasks change them all the time.
fn fold(s: &str) -> String {
    let (mut out, mut braces) = (String::new(), false);
    for c in s.to_lowercase().chars() {
        match c {
            '{' => braces = true,
            '}' if braces => {
                braces = false;
                out.push('*');
            }
            _ if braces => {}
            '\r' | '\n' => out.push(' '),
            c if c.is_ascii_digit() => {
                if !out.ends_with('#') {
                    out.push('#');
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// What was seen so far. Tasks have a list of their own.
const TASKS: &str = "autoruns-tasks.txt";
const PLAIN: &str = "autoruns-known.txt";

/// Entries that were not there the last time. Tasks have a list of their own: a look that cannot read them must not take stock.
pub fn first_seen(now: &[Entry]) -> Vec<Entry> {
    let (tasks, plain): (Vec<&Entry>, Vec<&Entry>) = now.iter().partition(|e| matches!(e.source, Source::Task | Source::Timed));
    let mut out = vec![];
    for (list, part) in [(TASKS, tasks), (PLAIN, plain)] {
        if !part.is_empty() && (list == PLAIN || closed::shorten(list)) {
            let ids: Vec<String> = part.iter().map(|e| id(e)).collect();
            out.extend(known::first(list, &ids).into_iter().map(|i| part[i].clone()));
        }
    }
    out
}

const NO_NOTICE: &str = "autoruns-no-notice";

pub fn warn_on() -> bool {
    known::on(NO_NOTICE)
}

pub fn set_warn(on: bool) -> bool {
    known::set_on(NO_NOTICE, on)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(source: Source, name: &str, command: &str) -> Entry {
        Entry { source, name: name.into(), command: command.into(), file: String::new(), last: String::new(), start: Start::default() }
    }

    #[test]
    fn an_update_is_no_new_entry() {
        let g = |v: &str, id: &str| id_of(&format!(r"\GoogleUpdaterTaskSystem{v}{{{id}}}"), &format!(r"C:\Google\{v}\updater.exe --wake"));
        fn id_of(n: &str, c: &str) -> String {
            id(&e(Source::Timed, n, c))
        }
        assert_eq!(g("144.0.7547.0", "A1-B2"), g("145.0.1.12", "C3-D4"));
        assert_ne!(id(&e(Source::Run, "a", r"C:\a.exe")), id(&e(Source::Run, "a", r"C:\Temp\a.exe")));
        assert_ne!(id(&e(Source::Run, "a", "cmd /c x")), id(&e(Source::Run, "a", "cmd /c y")));
        assert_ne!(id(&e(Source::Run, "a", "x")), id(&e(Source::Once, "a", "x")));
        assert!(!id(&e(Source::Run, "a\nb", "x")).contains('\n'), "one line each");
        // the lists on the PCs hold these lines: another spelling would tell everything again
        assert_eq!(id(&e(Source::Run, r"Up{A-1}", r"C:\V1.20\up.exe /x 3")), r"Run|up*|c:\v#.#\up.exe /x #");
        assert_eq!(id(&e(Source::Timed, r"\Up{A-1}", r"C:\V1.20\up.exe")), r"Timed|\up*|c:\v#.#\up.exe");
        assert_eq!(id(&e(Source::Timed, r"\Up{A-1}", r"C:\V1.20\up.exe /x 3")), closed::short(r"Timed|\up*|c:\v#.#\up.exe /x #".into()), "a line of an older version");
    }
}
