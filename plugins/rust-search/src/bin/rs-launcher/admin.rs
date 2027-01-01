//! "Run as administrator" for a search result: right click, or Ctrl+Shift+Enter.
use crate::*;
use winy_common::apps::{self, AdminVerb};

pub(crate) enum Admin {
    /// A tool of Windows, by its command.
    Tool(String, String),
    /// A program, a script or a shortcut.
    File(String),
    App(AdminVerb),
}

/// A tool of Windows among the instant rows. Not the command of a mod: that would run without a look at it.
fn tool(row: &str) -> Option<(String, String)> {
    let command = quick::split(row)?.3.strip_prefix("run:").filter(|c| run::describe(c).is_some())?;
    Some(command_parts(command)).filter(|(file, _)| run::can_admin(file))
}

/// Without asking Windows, so for an app it is a guess: most Store apps have no such start and open as usual.
pub(crate) fn likely(row: &str) -> bool {
    if quick::split(row).is_some() { tool(row).is_some() } else { apps::id_of(row).is_some() || run::can_admin(row) }
}

/// None for documents, folders and everything else that is no program.
pub(crate) fn of(row: &str) -> Option<Admin> {
    if quick::split(row).is_some() {
        return tool(row).map(|(file, args)| Admin::Tool(file, args));
    }
    if let Some(id) = apps::id_of(row) {
        return AdminVerb::of(row).map(Admin::App).or_else(|| apps::program_path(id).filter(|p| run::can_admin(p)).map(Admin::File));
    }
    // a shortcut that names no file starts an app; one to a document or a folder, and a folder called "a.com", cannot start so
    let program = run::can_admin(row) && !std::path::Path::new(row).is_dir() && apps::shortcut_file(row).is_none_or(|to| run::can_admin(&to));
    program.then(|| Admin::File(row.into()))
}

/// The tool of Windows with this name, by its whole path. A bare name is looked for in the working folder first, where any program could
/// have put a "cmd.exe" that would get administrator rights then.
pub(crate) fn of_windows(name: &str, there: impl Fn(&std::path::Path) -> bool) -> Option<String> {
    if name.is_empty() || name.contains(['\\', '/', ':']) { return None; }
    let windows = std::path::PathBuf::from(winy_common::launch::windows_dir());
    let dirs = [windows.join("System32"), windows.join(r"System32\WindowsPowerShell\v1.0"), windows];
    dirs.iter().flat_map(|d| ["", ".exe", ".msc"].map(|x| d.join(format!("{name}{x}")))).find(|p| there(p)).map(|p| p.to_string_lossy().into_owned())
}

/// Ctrl+Shift+Enter before the rows were there: the first of them may be any file with such a name, and nobody has seen it.
pub(crate) fn known(row: &str) -> bool {
    quick::split(row).is_some() || apps::id_of(row).is_some() || is_app(row)
}

pub(crate) unsafe fn start(h: HWND, row: &str, how: Admin) {
    AllowSetForegroundWindow(u32::MAX); // while we are still in front: Windows' question may come to the front
    hide(h);
    if let Some(name) = apps::usage_name(row, apps::name_of) {
        std::thread::spawn(move || winy_common::usage::bump(&name));
    }
    match how {
        Admin::Tool(file, args) => {
            start_cmd(file, args, true, None);
        }
        Admin::File(path) => {
            if apps::id_of(row).is_none() { recent::remember(row); }
            ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide(&path).as_ptr(), null(), null(), SW_SHOWNORMAL);
        }
        Admin::App(app) => app.start(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_is_taken_from_the_folder_of_windows() {
        let there = |p: &std::path::Path| [r"\System32\cmd.exe", r"\System32\services.msc", r"\regedit.exe", r"\v1.0\powershell.exe"].iter().any(|e| p.to_string_lossy().ends_with(e));
        for (name, end) in [("cmd", r"\System32\cmd.exe"), ("services.msc", r"\System32\services.msc"), ("regedit", r"\regedit.exe"), ("powershell", r"\v1.0\powershell.exe")] {
            assert!(of_windows(name, there).unwrap().ends_with(end), "{name}");
        }
        for other in ["wt", "", r"C:\a\cmd.exe", r"..\cmd"] {
            assert_eq!(of_windows(other, there), None, "{other}");
        }
    }

    #[test]
    fn programs_and_tools_but_no_documents_or_mods() {
        let instant = |act: &str| quick::row("title", "sub", "", act);
        for row in [r"C:\a\setup.exe", r"C:\a\run.bat", r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\App.lnk", r"shell:AppsFolder\Some.App_x!App"] {
            assert!(likely(row), "{row}");
        }
        for act in ["run:cmd", "run:powershell", "run:regedit", "run:services.msc", "run:wt"] {
            assert!(likely(&instant(act)) && matches!(of(&instant(act)), Some(Admin::Tool(..))), "{act}");
        }
        for act in ["run:format c:", r"run:C:\mods\own.exe", "run:ms-settings:display", "run:shell:startup", "run:%temp%", "copy:4", "kill:12", "store"] {
            assert!(!likely(&instant(act)) && of(&instant(act)).is_none(), "{act}");
        }
        assert!(known(&instant("run:cmd")) && known(r"shell:AppsFolder\Some.App_x!App") && known(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\App.lnk") && !known(r"C:\a\setup.exe"));
        for row in [r"C:\a\letter.pdf", r"C:\a\folder", r"C:\a\note.txt"] {
            assert!(!likely(row) && of(row).is_none(), "{row}");
        }
    }
}
