//! Scheduled tasks, asked from the Task Scheduler itself (its files are for administrators), and shortcuts.
use super::{Entry, Source, Start, sources::{Who, file_of, file_of_task}};
use crate::{reg, sensors::{DAY, stamp}};
use windows::Win32::{
    Foundation::{VARIANT_FALSE, VARIANT_TRUE},
    System::{
        Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, IPersistFile, STGM_READ},
        TaskScheduler::{IRegisteredTask, ITaskFolder, ITaskService, TASK_ENUM_HIDDEN, TaskScheduler},
        Variant::VARIANT,
    },
    UI::Shell::{IShellLinkW, ShellLink},
};
use windows_core::{BSTR, HSTRING, Interface};

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// The texts of all elements `<tag ..>`.
pub(super) fn tags<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let (mut out, mut rest) = (vec![], xml);
    while let Some(i) = rest.find(&open) {
        rest = &rest[i + open.len()..];
        if !rest.starts_with(|c: char| c == '>' || c.is_whitespace()) {
            continue; // <ExecX>, <Exec/>
        }
        let Some((head, body)) = rest.split_once('>') else { break };
        rest = body;
        if !head.ends_with('/') {
            let Some((text, after)) = body.split_once(&close) else { break };
            out.push(text);
            rest = after;
        }
    }
    out
}

#[derive(Debug, PartialEq)]
enum Action {
    Run {
        line: String,
        /// Without its arguments, always in quotes: a file may have spaces, or no `.exe`.
        program: String,
        /// The folder it starts in.
        dir: String,
    },
    /// A COM class, by its id.
    Class(String),
}

/// What a task does and whether it starts with the PC or a sign-in; None: nothing starts it by itself.
fn parse(xml: &str) -> Option<(Vec<Action>, bool)> {
    let triggers = *tags(xml, "Triggers").first()?;
    if !triggers.contains('<') {
        return None;
    }
    let at_start = triggers.contains("<LogonTrigger") || triggers.contains("<BootTrigger");
    let text = |x: &str, t: &str| tags(x, t).first().map(|s| unescape(s.trim())).filter(|s| !s.is_empty());
    let mut out: Vec<Action> = tags(xml, "Exec")
        .into_iter()
        .filter_map(|x| {
            let c = text(x, "Command")?;
            let program = if c.starts_with('"') { c.clone() } else { format!("\"{c}\"") };
            let c = if c.contains(' ') && !c.starts_with('"') { format!("\"{c}\"") } else { c };
            Some(Action::Run { line: text(x, "Arguments").map_or(c.clone(), |a| format!("{c} {a}")), program, dir: text(x, "WorkingDirectory").unwrap_or_default() })
        })
        .collect();
    out.extend(tags(xml, "ComHandler").into_iter().filter_map(|x| text(x, "ClassId")).map(Action::Class));
    (!out.is_empty()).then_some((out, at_start))
}

/// A Task Scheduler date (days since 1899-12-30, local time); before 2000 it means never.
fn date(d: f64) -> String {
    if d < 36_526.0 || d > 2_000_000.0 { String::new() } else { stamp(((d + 109_205.0) * DAY as f64) as u64) }
}

const CLASSES: &str = r"Software\Classes\CLSID";

/// The library of a COM class, from the first of `roots` that knows one.
fn class_file(id: &str, roots: &[&str], who: Who) -> String {
    roots
        .iter()
        .flat_map(|root| ["InprocServer32", "LocalServer32"].map(|s| format!(r"{root}\{CLASSES}\{id}\{s}")))
        .find_map(|k| reg::get_text(&k, "").filter(|s| !s.is_empty()))
        .map_or(String::new(), |c| file_of(&c, who))
}

/// What a task of Windows would run without what this account changed: every program of the account can put a file of its own in
/// front of a COM class or of %windir%. Empty: a class without a file, such as one that a service has. None: nothing to ask.
pub fn file_of_pc(command: &str) -> Option<String> {
    if command.starts_with('{') {
        return reg::exists(&format!(r"HKLM\{CLASSES}\{command}"), None).then(|| class_file(command, &["HKLM"], Who::Pc));
    }
    command.contains('%').then(|| file_of(command, Who::Pc))
}

/// Whether the task runs as the system and not as a person.
fn runs_as_system(xml: &str) -> bool {
    tags(xml, "Principal").iter().flat_map(|p| tags(p, "UserId")).any(|id| {
        let id = id.trim().to_ascii_uppercase();
        matches!(id.rsplit('\\').next().unwrap_or(""), "S-1-5-18" | "S-1-5-19" | "S-1-5-20" | "SYSTEM" | "LOCAL SERVICE" | "NETWORK SERVICE")
    })
}

unsafe fn add(t: &IRegisteredTask, out: &mut Vec<Entry>) -> windows_core::Result<()> {
    unsafe {
        if t.Enabled()? != VARIANT_TRUE {
            return Ok(());
        }
        let xml = t.Xml()?.to_string();
        let Some((actions, at_start)) = parse(&xml) else { return Ok(()) };
        let (name, last) = (t.Path()?.to_string(), t.LastRunTime().map_or(String::new(), date));
        let source = if at_start { Source::Task } else { Source::Timed };
        let (start, who) = (Start::read(&xml), if runs_as_system(&xml) { Who::Pc } else { Who::Account });
        for a in actions {
            out.push(match a {
                Action::Run { line, program, dir } => Entry { last: last.clone(), start, file: file_of_task(&program, &dir, who), source, name: name.clone(), command: line },
                Action::Class(id) => Entry { source, name: name.clone(), file: if who == Who::Pc { class_file(&id, &["HKLM"], who) } else { class_file(&id, &["HKCU", "HKLM"], who) }, command: id, last: last.clone(), start },
            });
        }
    }
    Ok(())
}

unsafe fn folder(path: &str) -> windows_core::Result<ITaskFolder> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED); // already initialized on this thread (either model) is fine
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let v = VARIANT::default();
        s.Connect(&v, &v, &v, &v)?;
        s.GetFolder(&BSTR::from(path))
    }
}

/// `\A\B\name` -> (`\A\B`, `name`); None for what is no full path of a task.
pub fn task_parts(path: &str) -> Option<(&str, &str)> {
    let fits = path.starts_with('\\') && path.len() <= 1024 && !path.chars().any(|c| c.is_control() || "/:*?\"<>|".contains(c)) && !path[1..].split('\\').any(|p| matches!(p, "" | "." | ".."));
    let (dir, name) = path.rsplit_once('\\').filter(|_| fits)?;
    Some((if dir.is_empty() { "\\" } else { dir }, name))
}

const NO_FILE: u32 = 0x8007_0002;
const NO_PATH: u32 = 0x8007_0003;

unsafe fn get(path: &str) -> windows_core::Result<IRegisteredTask> {
    let (dir, name) = task_parts(path).ok_or_else(|| windows_core::Error::from(windows_core::HRESULT(NO_FILE as i32)))?;
    unsafe { folder(dir)?.GetTask(&BSTR::from(name)) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    On,
    Off,
    Gone,
    /// There, but this account may not read it.
    Hidden,
}

pub fn task_state(path: &str) -> State {
    match unsafe { get(path).and_then(|t| t.Enabled()) } {
        Ok(on) if on == VARIANT_TRUE => State::On,
        Ok(_) => State::Off,
        Err(e) if matches!(e.code().0 as u32, NO_FILE | NO_PATH) => State::Gone,
        Err(_) => State::Hidden,
    }
}

/// What Settings switched off: a value per task, named by its path, with the time (ms). In HKLM, where only an administrator writes.
pub const TASKS_OFF: &str = r"HKLM\SOFTWARE\Winy\tasks-off";

/// (path of the task, when)
pub fn switched_off() -> Vec<(String, String)> {
    reg::values(TASKS_OFF).into_iter().map(|(path, ty, when)| (path, reg::text(ty, &when).unwrap_or_default())).collect()
}

/// A file in %APPDATA%\Winy: a line for each time that the bar saw a task on again after it was switched off.
pub const BACK: &str = "autoruns-back.txt";

pub fn back_line(path: &str, when: &str) -> String {
    format!("{}|{when}", path.to_lowercase())
}

/// The tasks that were switched off here and that the bar tells of when they are on again: it does that once.
pub fn watched() -> Vec<String> {
    let told = crate::known::lines(BACK);
    switched_off().into_iter().filter(|t| !told.contains(&back_line(&t.0, &t.1))).map(|t| t.0).collect()
}

/// What one task runs, as `tasks` lists it; empty when it is off, gone or nothing starts it.
pub fn task(path: &str) -> Vec<Entry> {
    let mut out = vec![];
    let _ = unsafe { get(path).and_then(|t| add(&t, &mut out)) };
    out
}

/// Needs administrator rights for most tasks. Ends nothing that runs. True when Windows says afterwards that it is so.
pub fn set_task(path: &str, on: bool) -> bool {
    let _ = unsafe { get(path).and_then(|t| t.SetEnabled(if on { VARIANT_TRUE } else { VARIANT_FALSE })) };
    task_state(path) == if on { State::On } else { State::Off }
}

/// Every enabled task that something starts, hidden ones too; None when the Task Scheduler does not answer.
pub fn tasks() -> Option<Vec<Entry>> {
    unsafe {
        let mut todo: Vec<ITaskFolder> = vec![folder("\\").ok()?];
        let mut out = vec![];
        while let Some(f) = todo.pop() {
            if let Ok(list) = f.GetTasks(TASK_ENUM_HIDDEN.0) {
                for i in 1..=list.Count().unwrap_or(0) {
                    if let Ok(t) = list.get_Item(&VARIANT::from(i)) {
                        let _ = add(&t, &mut out); // one that cannot be read is left out
                    }
                }
            }
            if let Ok(list) = f.GetFolders(0) {
                todo.extend((1..=list.Count().unwrap_or(0)).filter_map(|i| list.get_Item(&VARIANT::from(i)).ok()));
            }
        }
        Some(out)
    }
}

/// The command line behind a .lnk file.
pub(super) fn shortcut(path: &str) -> Option<String> {
    if !path.to_ascii_lowercase().ends_with(".lnk") {
        return None;
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(path), STGM_READ).ok()?;
        let (mut file, mut args) = ([0u16; 1024], [0u16; 1024]);
        l.GetPath(&mut file, std::ptr::null_mut(), 0).ok()?;
        let _ = l.GetArguments(&mut args);
        let text = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]);
        Some(text(&file)).filter(|f| !f.is_empty()).map(|f| format!("\"{f}\" {}", text(&args)).trim_end().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_task() {
        let xml = r#"<Task><Triggers><LogonTrigger><Enabled>true</Enabled></LogonTrigger></Triggers><Actions Context="Author"><Exec id="a"><Command>C:\Program Files\App\up.exe</Command><Arguments>/s &amp; /x</Arguments></Exec><Exec/><ComHandler><ClassId>{AB}</ClassId></ComHandler></Actions></Task>"#;
        let (actions, at_start) = parse(xml).unwrap();
        assert!(at_start);
        assert_eq!(actions, [Action::Run { line: r#""C:\Program Files\App\up.exe" /s & /x"#.into(), program: r#""C:\Program Files\App\up.exe""#.into(), dir: String::new() }, Action::Class("{AB}".into())]);
        let dir = xml.replace("</Arguments>", r"</Arguments><WorkingDirectory>C:\A &amp; B</WorkingDirectory>");
        assert!(matches!(&parse(&dir).unwrap().0[0], Action::Run { dir, .. } if dir == r"C:\A & B"));
        // the line stays as it always was: it is what a task is remembered by
        let short = xml.replace(r"C:\Program Files\App\up.exe", r"C:\App\up").replace("/s &amp; /x", "-o pool.com");
        assert_eq!(parse(&short).unwrap().0[0], Action::Run { line: r"C:\App\up -o pool.com".into(), program: r#""C:\App\up""#.into(), dir: String::new() });
        assert!(!parse(&xml.replace("LogonTrigger", "CalendarTrigger")).unwrap().1, "at a time");
        assert_eq!(parse(&xml.replace("<LogonTrigger><Enabled>true</Enabled></LogonTrigger>", "")), None, "only by hand");
        assert_eq!(parse("<Task><Triggers /><Actions/></Task>"), None);
    }

    #[test]
    fn a_task_of_the_system_does_not_know_what_the_account_says() {
        let xml = |id: &str| format!("<Task><Triggers><LogonTrigger><UserId>S-1-5-18</UserId></LogonTrigger></Triggers><Principals><Principal id=\"A\"><UserId>{id}</UserId></Principal></Principals></Task>");
        assert!(["S-1-5-18", "SYSTEM", r"NT AUTHORITY\LOCAL SERVICE"].iter().all(|id| runs_as_system(&xml(id))));
        assert!(!["S-1-5-21-1-2-3-1001", r"PC\joe", ""].iter().any(|id| runs_as_system(&xml(id))));
        assert_eq!(file_of_pc(r"C:\a.exe"), None);
        assert_eq!(file_of_pc(r"%windir%\a.exe"), Some(format!(r"{}\a.exe", crate::launch::windows_dir())));
        assert_eq!(file_of_pc("{00000000-0000-0000-0000-00000000F00D}"), None, "nobody knows it");
    }

    #[test]
    fn a_path_of_a_task_has_a_folder_and_a_name() {
        for (path, want) in [(r"\x", (r"\", "x")), (r"\A B\c", (r"\A B", "c")), (r"\A\B\c d", (r"\A\B", "c d"))] {
            assert_eq!(task_parts(path), Some(want), "{path}");
        }
        for path in ["", "x", r"\", r"\A\", r"\A\..\b", r"\\server\x", "\\a\"b", "\\a\nb", r"\a/b", r"C:\a"] {
            assert_eq!(task_parts(path), None, "{path}");
        }
        assert_eq!(task_state(r"\winy no such task"), State::Gone);
        assert!(task(r"\winy no such task").is_empty() && !set_task(r"\winy no such task", false));
    }

    #[test]
    fn last_runs_read_as_dates() {
        assert_eq!(date(46_382.5), "2026-12-26 12:00");
        assert_eq!(date(0.0), "");
        assert_eq!(date(36_494.0), "", "Windows' way to say never");
    }
}
