//! Closes a folder to one account. An entry on the folder alone is not enough: a file that was moved into it on the same drive, one
//! with permissions of its own and one that inherits nothing stay readable (measured). So every file is looked at, and those get an
//! entry of their own. All entries for this account are Winy's: taking them away gives back what was there.
use super::*;
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, GENERIC_ALL, INVALID_HANDLE_VALUE, LocalFree};
use windows_sys::Win32::Security::Authorization::*;
use windows_sys::Win32::Security::*;
use windows_sys::Win32::Storage::FileSystem::*;

const FULL: u32 = FILE_ALL_ACCESS;
const DENIED: u8 = 1; // ACCESS_DENIED_ACE_TYPE
const ALLOWED: u8 = 0;

pub(super) struct Sid(PSID);

impl Sid {
    pub(super) fn parse(text: &str) -> Option<Sid> {
        let mut p: PSID = null_mut();
        (unsafe { ConvertStringSidToSidW(wide(text).as_ptr(), &mut p) } != 0).then_some(Sid(p))
    }
    pub(super) fn ptr(&self) -> PSID {
        self.0
    }
}

impl Drop for Sid {
    fn drop(&mut self) {
        unsafe { LocalFree(self.0) };
    }
}

/// What a list of permissions says about the account.
#[derive(Default, Debug, PartialEq, Clone, Copy)]
pub(super) struct Said {
    /// An entry of its own, always read first.
    own: bool,
    inherited: bool,
    /// An entry of its own that lets somebody in is read before an inherited "no".
    allows: bool,
}

impl Said {
    pub(super) fn closed(self) -> bool {
        self.own || self.inherited && !self.allows
    }
}

struct Open(HANDLE);
impl Drop for Open {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn last(what: &str, path: &Path) -> String {
    format!("{what} {}: {}", path.display(), std::io::Error::last_os_error())
}

/// Reads and changes permissions only: no content is read, a file that is only in the cloud is not fetched, a link is not followed.
fn open(path: &Path) -> Result<Open, String> {
    let text = path.to_string_lossy();
    let long = if text.starts_with(r"\\") { text.into_owned() } else { format!(r"\\?\{text}") };
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    let flags = FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;
    let h = unsafe { CreateFileW(wide(&long).as_ptr(), READ_CONTROL | WRITE_DAC, share, null(), OPEN_EXISTING, flags, null_mut()) };
    if h == INVALID_HANDLE_VALUE { Err(last("open", path)) } else { Ok(Open(h)) }
}

struct List {
    acl: *mut ACL,
    sd: PSECURITY_DESCRIPTOR,
}
impl Drop for List {
    fn drop(&mut self) {
        unsafe { LocalFree(self.sd) };
    }
}

fn read(h: &Open, path: &Path) -> Result<List, String> {
    let mut l = List { acl: null_mut(), sd: null_mut() };
    match unsafe { GetSecurityInfo(h.0, SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, null_mut(), null_mut(), &mut l.acl, null_mut(), &mut l.sd) } {
        ERROR_SUCCESS => Ok(l),
        e => Err(format!("permissions of {}: error {e}", path.display())),
    }
}

fn said(l: &List, sid: &Sid) -> Said {
    let mut out = Said::default();
    if l.acl.is_null() {
        return Said { allows: true, ..out }; // no list at all: open to everybody
    }
    for i in 0..unsafe { (*l.acl).AceCount } as u32 {
        let mut p = null_mut();
        if unsafe { GetAce(l.acl, i, &mut p) } == 0 {
            continue;
        }
        let head = unsafe { *(p as *const ACE_HEADER) };
        let inherited = head.AceFlags & INHERITED_ACE as u8 != 0;
        if head.AceFlags & INHERIT_ONLY_ACE as u8 != 0 {
            continue; // for what is in it, not for itself
        }
        match head.AceType {
            DENIED => {
                let a = unsafe { &*(p as *const ACCESS_DENIED_ACE) };
                let all = a.Mask & FULL == FULL || a.Mask & GENERIC_ALL != 0;
                if all && unsafe { EqualSid(&raw const a.SidStart as PSID, sid.ptr()) } != 0 {
                    if inherited { out.inherited = true } else { out.own = true }
                }
            }
            ALLOWED => out.allows |= !inherited,
            _ => out.allows |= !inherited, // conditional and callback entries: rather one entry too many
        }
    }
    out
}

/// Puts an entry for the account in front of the others.
fn deny(h: &Open, l: &List, sid: &Sid, dir: bool, path: &Path) -> Result<(), String> {
    let who = TRUSTEE_W { TrusteeForm: TRUSTEE_IS_SID, TrusteeType: TRUSTEE_IS_USER, ptstrName: sid.ptr().cast(), ..unsafe { zeroed() } };
    let below = if dir { OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE } else { NO_INHERITANCE };
    let entry = EXPLICIT_ACCESS_W { grfAccessPermissions: FULL, grfAccessMode: DENY_ACCESS, grfInheritance: below, Trustee: who };
    let mut new: *mut ACL = null_mut();
    let e = unsafe { SetEntriesInAclW(1, &entry, l.acl, &mut new) };
    if e != ERROR_SUCCESS {
        return Err(format!("permissions of {}: error {e}", path.display()));
    }
    let r = write(h, l, new, path);
    unsafe { LocalFree(new.cast()) };
    r
}

/// Takes the entries for the account out. REVOKE_ACCESS does not do that: it only looks for those that let somebody in.
fn undeny(h: &Open, l: &List, sid: &Sid, path: &Path) -> Result<(), String> {
    for i in (0..unsafe { (*l.acl).AceCount } as u32).rev() {
        let mut p = null_mut();
        if unsafe { GetAce(l.acl, i, &mut p) } == 0 {
            continue;
        }
        let a = unsafe { &*(p as *const ACCESS_DENIED_ACE) };
        let ours = a.Header.AceType == DENIED && a.Header.AceFlags & INHERITED_ACE as u8 == 0 && unsafe { EqualSid(&raw const a.SidStart as PSID, sid.ptr()) } != 0;
        if ours && unsafe { DeleteAce(l.acl, i) } == 0 {
            return Err(last("permissions of", path));
        }
    }
    write(h, l, l.acl, path)
}

fn write(h: &Open, l: &List, acl: *const ACL, path: &Path) -> Result<(), String> {
    // a file that inherits nothing goes on inheriting nothing
    let (mut control, mut rev) = (0, 0);
    unsafe { GetSecurityDescriptorControl(l.sd, &mut control, &mut rev) };
    let keep = if control & SE_DACL_PROTECTED != 0 { PROTECTED_DACL_SECURITY_INFORMATION } else { 0 };
    match unsafe { SetSecurityInfo(h.0, SE_FILE_OBJECT, DACL_SECURITY_INFORMATION | keep, null_mut(), null_mut(), acl, null()) } {
        ERROR_SUCCESS => Ok(()),
        e => Err(format!("permissions of {}: error {e}", path.display())),
    }
}

/// Everything in `top`, itself first. Links to other places are left alone: what they lead to has its own permissions.
fn walk(top: &Path, each: &mut dyn FnMut(&Path, bool)) -> Result<(), String> {
    let mut todo = vec![top.to_path_buf()];
    each(top, true);
    while let Some(dir) = todo.pop() {
        for f in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let f = f.map_err(|e| format!("{}: {e}", dir.display()))?;
            let kind = f.file_type().map_err(|e| format!("{}: {e}", f.path().display()))?;
            if kind.is_symlink() {
                continue;
            }
            each(&f.path(), kind.is_dir());
            if kind.is_dir() {
                todo.push(f.path());
            }
        }
    }
    Ok(())
}

/// Closes `top` and everything in it. Returns how many entries were missing. Err: something may still be readable.
pub(super) fn close(top: &Path, sid: &Sid) -> Result<usize, String> {
    let (mut added, mut failed) = (0, None);
    walk(top, &mut |p, dir| {
        // the folder itself has an entry of its own; Windows hands it on to what is in it and to what is made there later
        let done = open(p).and_then(|h| {
            let l = read(&h, p)?;
            let s = said(&l, sid);
            if if p == top { s.own } else { s.closed() } {
                return Ok(false);
            }
            deny(&h, &l, sid, dir, p)?;
            if said(&read(&h, p)?, sid).own { Ok(true) } else { Err(format!("{} is still open", p.display())) }
        });
        match done {
            Ok(new) => added += new as usize,
            Err(_) if !p.exists() => {} // deleted meanwhile
            Err(e) => failed = failed.take().or(Some(e)),
        }
    })?;
    failed.map_or(Ok(added), Err)
}

/// Takes every entry for the account away again.
pub(super) fn reopen(top: &Path, sid: &Sid) -> Result<(), String> {
    let mut failed = None;
    walk(top, &mut |p, _| {
        let done = open(p).and_then(|h| {
            let l = read(&h, p)?;
            if said(&l, sid).own { undeny(&h, &l, sid, p) } else { Ok(()) }
        });
        if let Err(e) = done {
            failed = failed.take().or(Some(e));
        }
    })?;
    failed.map_or(Ok(()), Err)
}

/// Whether this drive keeps permissions at all: a USB stick with exFAT does not.
pub(super) fn keeps_permissions(path: &Path) -> bool {
    const PERSISTENT_ACLS: u32 = 8;
    let root: String = path.to_string_lossy().chars().take(3).collect();
    let mut flags = 0;
    unsafe { GetVolumeInformationW(wide(&root).as_ptr(), null_mut(), 0, null_mut(), null_mut(), &mut flags, null_mut(), 0) != 0 && flags & PERSISTENT_ACLS != 0 }
}

/// An administrator may not change files that belong to somebody else, unless these two rights are switched on.
pub(super) fn rights() {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let mut t = null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t) } == 0 {
        return;
    }
    for name in ["SeBackupPrivilege", "SeRestorePrivilege"] {
        let mut p = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: unsafe { zeroed() }, Attributes: SE_PRIVILEGE_ENABLED }] };
        unsafe {
            if LookupPrivilegeValueW(null(), wide(name).as_ptr(), &mut p.Privileges[0].Luid) != 0 {
                AdjustTokenPrivileges(t, 0, &p, 0, null_mut(), null_mut());
            }
        }
    }
    unsafe { CloseHandle(t) };
}
