use windows::Win32::UI::{
    Shell::{BHID_SFUIObject, CMF_NORMAL, CMINVOKECOMMANDINFO, GCS_VERBA, IContextMenu, IShellItem, SHCreateItemFromParsingName},
    WindowsAndMessaging::{CreatePopupMenu, DestroyMenu, SW_SHOWNORMAL},
};
use windows::core::{PCSTR, PCWSTR, PSTR};

/// "Run as administrator" in Windows' own menu of an app. It belongs to the thread that asked for it.
pub struct AdminVerb {
    menu: IContextMenu,
    offset: usize,
}

impl AdminVerb {
    /// `row`: `shell:AppsFolder\<app id>`. None: Windows does not offer it, as for most Store apps. Takes a moment: ask only when needed.
    pub fn of(row: &str) -> Option<Self> {
        let path: Vec<u16> = row.encode_utf16().chain([0]).collect();
        unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None).ok()?;
            let menu: IContextMenu = item.BindToHandler(None, &BHID_SFUIObject).ok()?;
            let popup = CreatePopupMenu().ok()?;
            let result = menu.QueryContextMenu(popup, 0, 1, 0x7fff, CMF_NORMAL);
            let offset = if result.is_ok() {
                (0..(result.0 as usize & 0xffff)).find(|&offset| {
                    let mut verb = [0u8; 64];
                    menu.GetCommandString(offset, GCS_VERBA, None, PSTR(verb.as_mut_ptr()), verb.len() as u32).is_ok()
                        && verb[..6].eq_ignore_ascii_case(b"runas\0")
                })
            } else {
                None
            };
            let _ = DestroyMenu(popup);
            offset.map(|offset| Self { menu, offset })
        }
    }

    pub fn start(self) {
        // Numeric command offsets belong to the same IContextMenu that supplied the verb.
        let info = CMINVOKECOMMANDINFO {
            cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
            lpVerb: PCSTR(self.offset as *const u8),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        let _ = unsafe { self.menu.InvokeCommand(&info) };
    }
}
