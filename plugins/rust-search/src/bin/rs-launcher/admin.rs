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
    run::can_admin(row).then(|| Admin::File(row.into()))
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
        for row in [r"C:\a\letter.pdf", r"C:\a\folder", r"C:\a\note.txt"] {
            assert!(!likely(row) && of(row).is_none(), "{row}");
        }
    }
}
