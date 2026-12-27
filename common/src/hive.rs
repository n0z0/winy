//! Registry files of accounts that are not signed in (NTUSER.DAT). One that is open here cannot be opened by a sign-in at that
//! moment, so it is held only as long as a few values take, and never for an account that might be signing in on its own accord:
//! see plugins/debloat/src/keep/accounts.rs.
use std::path::Path;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, LUID},
    Security::{AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY},
    System::{
        Registry::{HKEY_USERS, RegLoadKeyW, RegUnLoadKeyW},
        Threading::{GetCurrentProcess, OpenProcessToken},
    },
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Loading and unloading need two rights that an administrator has but that are switched off.
fn allow() {
    unsafe {
        let mut t: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t) == 0 {
            return;
        }
        for name in ["SeBackupPrivilege", "SeRestorePrivilege"] {
            let mut id = LUID { LowPart: 0, HighPart: 0 };
            if LookupPrivilegeValueW(std::ptr::null(), wide(name).as_ptr(), &mut id) != 0 {
                let p = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: id, Attributes: SE_PRIVILEGE_ENABLED }] };
                AdjustTokenPrivileges(t, 0, &p, 0, std::ptr::null_mut(), std::ptr::null_mut());
            }
        }
        CloseHandle(t);
    }
}

/// Runs `f` with the path under which `file` can be reached (`HKU\<name>`). None when the file could not be opened.
pub fn with<T>(file: &Path, name: &str, f: impl FnOnce(&str) -> T) -> Option<T> {
    allow();
    let (key, file) = (wide(name), wide(&file.display().to_string()));
    if unsafe { RegLoadKeyW(HKEY_USERS, key.as_ptr(), file.as_ptr()) } != 0 {
        return None;
    }
    let r = f(&format!(r"HKU\{name}"));
    unsafe { RegUnLoadKeyW(HKEY_USERS, key.as_ptr()) };
    Some(r)
}
