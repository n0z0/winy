//! Files in the folders of the user, written by a program that has administrator rights (the bar has them): here with the rights
//! of a program without them, so that Windows refuses a place that the user could not write to either.
//!
//! Only work with files belongs inside. A program started in there would have all rights again, and COM may do its work on
//! another thread.
use std::{cell::Cell, io, path::Path, sync::OnceLock};

thread_local! { static INSIDE: Cell<bool> = const { Cell::new(false) }; }

pub fn inside() -> bool {
    INSIDE.get()
}

/// Runs `f` as this account without its administrator rights. When that cannot be done `f` does not run at all: a setting
/// that is not saved is better than a file in the wrong place. A program without such rights just runs `f`.
pub fn as_the_user<T>(f: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    if inside() || !crate::launch::elevated() {
        return f();
    }
    static TOKEN: OnceLock<Option<usize>> = OnceLock::new();
    let token = TOKEN.get_or_init(|| {
        crate::proc::elevated(); // remembered now: from inside it could not be asked
        token::without_rights().map(|t| t as usize)
    });
    let _back = token.and_then(|t| token::Borrowed::new(t as _)).ok_or(io::ErrorKind::PermissionDenied)?;
    f()
}

/// Makes the folder too.
pub fn write(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    let path = path.as_ref();
    as_the_user(|| {
        if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; }
        std::fs::write(path, bytes)
    })
}

/// In one step, so that another program never reads half of it.
pub fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    as_the_user(|| crate::style::write_atomic_bytes(path, bytes))
}

pub fn remove(path: impl AsRef<Path>) -> io::Result<()> {
    as_the_user(|| std::fs::remove_file(path))
}

pub fn copy(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<u64> {
    as_the_user(|| std::fs::copy(from, to))
}

pub fn make_dir(path: impl AsRef<Path>) -> io::Result<()> {
    as_the_user(|| std::fs::create_dir_all(path))
}

pub fn read(path: impl AsRef<Path>) -> io::Result<String> {
    as_the_user(|| std::fs::read_to_string(path))
}

/// Groups that open more than a standard account may: administrators of this PC and of its domain, and the helpers of both.
fn gives_rights(sid: &str) -> bool {
    let last = || sid.rsplit('-').next().and_then(|n| n.parse::<u32>().ok()).unwrap_or(0);
    if let Some(n) = sid.strip_prefix("S-1-5-32-") {
        return matches!(n, "544" | "547" | "548" | "549" | "550" | "551" | "556" | "569");
    }
    sid == "S-1-5-114" || (sid.starts_with("S-1-5-21-") && matches!(last(), 498 | 512 | 516..=520 | 526 | 527))
}

pub(crate) use token::name;

mod token {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, GENERIC_ALL, HANDLE, LocalFree},
        Security::{Authorization::ConvertSidToStringSidW, *},
        System::{SystemServices::SE_GROUP_INTEGRITY, Threading::{GetCurrentProcess, OpenProcessToken, SetThreadToken}},
    };

    /// This thread goes back to its own rights when this ends, also when a panic ends it.
    pub(super) struct Borrowed;
    impl Borrowed {
        pub(super) fn new(token: HANDLE) -> Option<Self> {
            (unsafe { SetThreadToken(null(), token) } != 0).then(|| {
                super::INSIDE.set(true);
                Borrowed
            })
        }
    }
    impl Drop for Borrowed {
        fn drop(&mut self) {
            super::INSIDE.set(false);
            if unsafe { RevertToSelf() } == 0 {
                std::process::abort(); // everything after this would run with the wrong rights
            }
        }
    }

    struct Own(HANDLE);
    impl Drop for Own {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }

    /// Aligned for the structures with pointers that Windows puts in there.
    unsafe fn ask(token: HANDLE, what: TOKEN_INFORMATION_CLASS) -> Option<Vec<u64>> {
        unsafe {
            let mut size = 0;
            GetTokenInformation(token, what, null_mut(), 0, &mut size);
            let mut room = vec![0u64; (size as usize).div_ceil(8).max(1)];
            (GetTokenInformation(token, what, room.as_mut_ptr().cast(), size, &mut size) != 0).then_some(room)
        }
    }

    pub(crate) unsafe fn name(sid: PSID) -> String {
        unsafe {
            let mut text = null_mut();
            if ConvertSidToStringSidW(sid, &mut text) == 0 { return String::new(); }
            let n = (0..).take_while(|&i| *text.add(i) != 0).count();
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(text, n));
            LocalFree(text.cast());
            s
        }
    }

    unsafe fn known(kind: WELL_KNOWN_SID_TYPE) -> Option<[u64; 9]> {
        let mut sid = [0u64; 9]; // SECURITY_MAX_SID_SIZE
        let mut size = size_of_val(&sid) as u32;
        (unsafe { CreateWellKnownSid(kind, null_mut(), sid.as_mut_ptr().cast(), &mut size) } != 0).then_some(sid)
    }

    /// Kept until the program ends. None for SYSTEM: that account has its rights by itself, not from a group.
    pub(super) fn without_rights() -> Option<HANDLE> {
        unsafe {
            let (mut own, mut less, mut ready) = (null_mut(), null_mut(), null_mut());
            if OpenProcessToken(GetCurrentProcess(), TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ADJUST_DEFAULT, &mut own) == 0 { return None; }
            let own = Own(own);
            let user = ask(own.0, TokenUser)?;
            let user = (*user.as_ptr().cast::<TOKEN_USER>()).User.Sid;
            if IsWellKnownSid(user, WinLocalSystemSid) != 0 { return None; }

            let groups = ask(own.0, TokenGroups)?;
            let groups = groups.as_ptr().cast::<TOKEN_GROUPS>();
            let groups = std::slice::from_raw_parts((&raw const (*groups).Groups).cast::<SID_AND_ATTRIBUTES>(), (*groups).GroupCount as usize);
            let off: Vec<_> = groups.iter().filter(|g| super::gives_rights(&name(g.Sid))).map(|g| SID_AND_ATTRIBUTES { Sid: g.Sid, Attributes: 0 }).collect();
            if off.is_empty() || CreateRestrictedToken(own.0, DISABLE_MAX_PRIVILEGE, off.len() as u32, off.as_ptr(), 0, null(), 0, null(), &mut less) == 0 { return None; }
            let less = Own(less);
            if DuplicateTokenEx(less.0, TOKEN_QUERY | TOKEN_IMPERSONATE | TOKEN_ADJUST_DEFAULT, null(), SecurityImpersonation, TokenImpersonation, &mut ready) == 0 { return None; }
            let ready = Own(ready);

            // what such a program of the user has: medium, new files are the user's own, and the user may change them
            let (mut medium, mut admins, mut system) = (known(WinMediumLabelSid)?, known(WinBuiltinAdministratorsSid)?, known(WinLocalSystemSid)?);
            let level = TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: medium.as_mut_ptr().cast(), Attributes: SE_GROUP_INTEGRITY as u32 } };
            let owner = TOKEN_OWNER { Owner: user };
            let mut acl = [0u64; 64];
            let list = acl.as_mut_ptr().cast::<ACL>();
            let who = [user, admins.as_mut_ptr().cast(), system.as_mut_ptr().cast()];
            let dacl = TOKEN_DEFAULT_DACL { DefaultDacl: list };
            let ok = InitializeAcl(list, size_of_val(&acl) as u32, ACL_REVISION) != 0
                && who.into_iter().all(|w| AddAccessAllowedAce(list, ACL_REVISION, GENERIC_ALL, w) != 0)
                && SetTokenInformation(ready.0, TokenIntegrityLevel, (&raw const level).cast(), size_of_val(&level) as u32 + GetLengthSid(level.Label.Sid)) != 0
                && SetTokenInformation(ready.0, TokenOwner, (&raw const owner).cast(), size_of_val(&owner) as u32) != 0
                && SetTokenInformation(ready.0, TokenDefaultDacl, (&raw const dacl).cast(), size_of_val(&dacl) as u32) != 0;
            ok.then(|| {
                let t = ready.0;
                std::mem::forget(ready);
                t
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_that_open_more() {
        for sid in ["S-1-5-32-544", "S-1-5-32-551", "S-1-5-114", "S-1-5-21-1-2-3-512", "S-1-5-21-1-2-3-519"] {
            assert!(gives_rights(sid), "{sid}");
        }
        // users, remote desktop users, interactive, everyone, a local account, domain users, the account 1512, medium
        for sid in ["S-1-5-32-545", "S-1-5-32-555", "S-1-5-4", "S-1-1-0", "S-1-5-113", "S-1-5-21-1-2-3-513", "S-1-5-21-1-2-3-1512", "S-1-16-8192", ""] {
            assert!(!gives_rights(sid), "{sid}");
        }
    }

    /// A folder that only administrators may write to. Without their rights (a PC of a developer) nothing is different, and only
    /// that `f` runs is tested.
    #[test]
    fn a_folder_for_administrators_is_closed_inside_and_open_again_after() {
        let dir = std::env::temp_dir().join(format!("winy-as-user-{}", std::process::id()));
        let (closed, open) = (dir.join("closed"), dir.join("open"));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(as_the_user(|| Ok(7)).unwrap(), 7);
        write(open.join("a.txt"), "a").unwrap();
        replace(&open.join("a.txt"), b"b").unwrap();
        assert_eq!(std::fs::read(open.join("a.txt")).unwrap(), b"b");
        if crate::launch::elevated() {
            for_administrators(&closed);
            let try_it = |n: &str| std::fs::write(closed.join(n), "x").map_err(|e| e.kind());
            assert_eq!(write(closed.join("one.txt"), "x").unwrap_err().kind(), io::ErrorKind::PermissionDenied);
            as_the_user(|| {
                assert_eq!(try_it("two.txt"), Err(io::ErrorKind::PermissionDenied));
                as_the_user(|| Ok(())).unwrap();
                assert!(inside() && crate::launch::elevated() && crate::proc::elevated(), "the program itself still has them");
                assert_eq!(try_it("two.txt"), Err(io::ErrorKind::PermissionDenied), "the inner one does not end the outer one");
                Ok(())
            })
            .unwrap();
            assert!(std::panic::catch_unwind(|| as_the_user(|| -> io::Result<()> { panic!("on purpose") })).is_err());
            assert!(!inside());
            assert_eq!(try_it("three.txt"), Ok(()), "its own rights again");
            assert_eq!(std::fs::read_dir(&closed).unwrap().count(), 1);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Nobody else has an entry there, also not the account of the test.
    fn for_administrators(dir: &Path) {
        use windows_sys::Win32::{Foundation::LocalFree, Security::{Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW, SECURITY_ATTRIBUTES}, Storage::FileSystem::CreateDirectoryW};
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        unsafe {
            let mut sd = std::ptr::null_mut();
            assert_ne!(ConvertStringSecurityDescriptorToSecurityDescriptorW(w("O:BAD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)").as_ptr(), 1, &mut sd, std::ptr::null_mut()), 0);
            let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
            assert_ne!(CreateDirectoryW(w(&dir.to_string_lossy()).as_ptr(), &sa), 0);
            LocalFree(sd);
        }
    }

    /// scripts/test-live.ps1: %APPDATA%\Winy leads to a folder for administrators, and this program has their rights.
    #[test]
    #[ignore]
    fn live_a_link_does_not_lead_a_write_away() {
        write_all_of_them();
        let there = std::env::var("WINY_LINK").unwrap();
        let names: Vec<_> = std::fs::read_dir(&there).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["kept.txt"]);
        assert_eq!(std::fs::read_to_string(Path::new(&there).join("kept.txt")).unwrap().trim(), "untouched");
    }

    /// The same with a folder of its own, where an older version left a file that belongs to the administrators.
    #[test]
    #[ignore]
    fn live_the_own_folder_is_written_as_before() {
        write_all_of_them();
        let dir = Path::new(&std::env::var("APPDATA").unwrap()).join("Winy");
        let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        assert_eq!(names, ["contacts.txt", "kept.txt", "list.txt", "notices.txt", "replaced.txt", "x-crash.log"]);
        assert!(crate::notices::all().len() == 1 && crate::contacts::all().len() == 1);
        assert!(std::fs::read_to_string(dir.join("kept.txt")).unwrap().contains("new"), "the file of the older version");
        assert!(crate::known::set("list.txt", "a", false) && crate::known::lines("list.txt").len() == 1);
        crate::notices::clear();
        assert!(!dir.join("notices.txt").exists());
    }

    fn write_all_of_them() {
        use crate::{contacts, known, notices};
        assert!(crate::launch::elevated(), "else there is nothing to see");
        let dir = Path::new(&std::env::var("APPDATA").unwrap()).join("Winy");
        notices::add(&[notices::Notice::new(notices::Kind::Camera, "a", "b")]);
        contacts::add(vec![contacts::Contact { program: "a.exe".into(), to: "b".into(), ..Default::default() }]);
        known::keep("list.txt", &["a".to_string(), "b".to_string()].into());
        known::set("kept.txt", "new", true);
        known::replace("replaced.txt", ["a".to_string()]);
        crate::crash::record(&dir.join("x-crash.log"), &"on purpose");
    }
}
