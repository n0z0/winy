//! The person's own shortcuts to Winy's programs: taskbar pins and the desktop. The update gave the programs new names
//! (`winy_common::renamed`) but does not write into anybody's folders as SYSTEM, so the file manager turns them once, as that person.
use std::path::{Path, PathBuf};
use windows::{
    Win32::{
        System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile, STGM_READWRITE},
        UI::Shell::{FOLDERID_Desktop, IShellLinkW, ShellLink},
    },
    core::{Interface, PCWSTR},
};
use winy_common::{reg, renamed::here};

const KEY: &str = r"HKCU\Software\Winy";
const DONE: &str = "ShortcutsRenamed";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn text(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())])
}

/// Points one shortcut at the program's new place; false when it already is, or is about something else.
fn turn(file: &Path, to: impl Fn(String) -> String) -> windows::core::Result<bool> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let name = wide(&file.to_string_lossy());
        link.cast::<IPersistFile>()?.Load(PCWSTR(name.as_ptr()), STGM_READWRITE)?;
        let mut b = [0u16; 1024];
        link.GetPath(&mut b, std::ptr::null_mut(), 4)?; // SLGP_RAWPATH
        let old = text(&b);
        let new = to(old.clone());
        if new == old {
            return Ok(false);
        }
        let mut index = 0;
        link.GetIconLocation(&mut b, &mut index)?;
        let icon = text(&b);
        if !icon.is_empty() {
            link.SetIconLocation(PCWSTR(wide(&to(icon)).as_ptr()), index)?;
        }
        link.SetPath(PCWSTR(wide(&new).as_ptr()))?;
        link.cast::<IPersistFile>()?.Save(PCWSTR(name.as_ptr()), true)?;
        Ok(true)
    }
}

/// Once per person, in the background.
pub fn follow() {
    if reg::get_dword(KEY, DONE) == Some(1) {
        return;
    }
    std::thread::spawn(move || {
        unsafe { _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let pinned = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned"));
        let dirs = pinned.iter().flat_map(|p| [p.join("TaskBar"), p.join("StartMenu")]).chain(super::known_dir(&FOLDERID_Desktop));
        for f in dirs.flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten()).map(|e| e.path()) {
            if f.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
                let _ = turn(&f, here); // one that is read-only or broken stays as it is
            }
        }
        reg::set_dword(KEY, DONE, 1);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_follows_its_program_and_keeps_its_arguments() {
        unsafe { _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let dir = std::env::temp_dir().join(format!("winy-links-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (old, new, file) = (dir.join("old.exe"), dir.join("new.exe"), dir.join("a.lnk"));
        std::fs::write(&old, "x").unwrap();
        std::fs::write(&new, "x").unwrap();
        let name = wide(&file.to_string_lossy());
        unsafe {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            l.SetPath(PCWSTR(wide(&old.to_string_lossy()).as_ptr())).unwrap();
            l.SetArguments(PCWSTR(wide("--bin").as_ptr())).unwrap();
            l.cast::<IPersistFile>().unwrap().Save(PCWSTR(name.as_ptr()), true).unwrap();
        }
        let to = |s: String| if s.to_lowercase().ends_with("old.exe") { new.to_string_lossy().into_owned() } else { s };
        assert!(turn(&file, to).unwrap());
        assert!(!turn(&file, to).unwrap(), "the second time there is nothing to do");
        unsafe {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            l.cast::<IPersistFile>().unwrap().Load(PCWSTR(name.as_ptr()), STGM_READWRITE).unwrap();
            let mut b = [0u16; 1024];
            l.GetPath(&mut b, std::ptr::null_mut(), 4).unwrap();
            assert!(text(&b).to_lowercase().ends_with("new.exe"));
            l.GetArguments(&mut b).unwrap();
            assert_eq!(text(&b), "--bin");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
