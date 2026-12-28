//! Shortcut files, written by Windows' own code in this process: a PowerShell for each took up to ten seconds on a slow PC.
use std::path::Path;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile, STGM_READWRITE};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{HSTRING, Interface};

/// Makes the shortcut, or points an existing one somewhere else and keeps the rest of it.
pub(crate) fn shortcut(lnk: &Path, target: &Path, args: &str) -> Result<(), String> {
    let write = || -> windows::core::Result<()> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); // fails when this thread already has another kind: either will do
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let file: IPersistFile = link.cast()?;
            if lnk.is_file() {
                let _ = file.Load(&HSTRING::from(lnk), STGM_READWRITE); // a broken one is written anew
            }
            link.SetPath(&HSTRING::from(target))?;
            link.SetArguments(&HSTRING::from(args))?;
            file.Save(&HSTRING::from(lnk), true)
        }
    };
    write().map_err(|e| format!("{}: {e}", lnk.display()))
}
