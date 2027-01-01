//! Folders in %ProgramData% for files that SYSTEM writes, or that a program with administrator rights does what they say. Every account
//! may make a folder in %ProgramData%, and who makes it first owns it: a link there would lead such a write to any place of the PC.
use crate::as_user::name;
use std::{fs::{File, OpenOptions}, io, os::windows::{ffi::OsStrExt, fs::{MetadataExt, OpenOptionsExt}, io::AsRawHandle}, path::{Path, PathBuf}, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::{Authorization::*, *},
    Storage::FileSystem::*,
};

/// Administrators and SYSTEM write, everybody reads.
const CLOSED: &str = "O:BAD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1200a9;;;BU)";
/// Everybody may also add files, which are their own then: what a folder in %ProgramData% has by itself.
const SHARED: &str = "O:BAD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1200a9;;;BU)(A;CI;0x116;;;BU)(A;OICIIO;GA;;;CO)";

/// Where the installer and the updater write down what they did, for everybody to read.
pub fn winy() -> PathBuf {
    PathBuf::from(crate::launch::program_data_dir()).join("plugin-launcher")
}

/// Makes the folder, or closes one that is there. One that somebody else made, or a link, is not trusted: it is moved aside.
pub fn secure(dir: &Path) -> io::Result<()> {
    hold(dir, CLOSED, true)
}

/// For the shared settings: programs without administrator rights may add files, but the folder is not theirs to replace.
pub fn share(dir: &Path) -> io::Result<()> {
    for _ in 0..3 {
        hold(dir, SHARED, false)?;
        // who may add files to a folder may also turn it into a link, as long as it is empty: one file in it nobody else can delete
        let stone = dir.join("about.txt");
        if !is_from_admin(&stone) {
            let _ = aside(&stone);
            OpenOptions::new().write(true).create_new(true).open(&stone).and_then(|mut f| io::Write::write_all(&mut f, b"The settings that the programs of Winy share.\r\n"))?;
        }
        if open(dir, FILE_READ_ATTRIBUTES).and_then(|at| is_plain_dir(&at))? { return Ok(()); }
    }
    Err(io::ErrorKind::PermissionDenied.into())
}

/// False also when there is none.
pub fn is_from_admin(path: &Path) -> bool {
    open(path, READ_CONTROL).and_then(|f| owner(&f)).is_ok_and(|(ours, _)| ours)
}

fn hold(dir: &Path, rights: &str, closed: bool) -> io::Result<()> {
    let rights = Rights::new(rights)?;
    for _ in 0..3 {
        match rights.make(dir) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            made => return made,
        }
        let at = match open(dir, READ_CONTROL | WRITE_DAC | WRITE_OWNER | FILE_READ_ATTRIBUTES) {
            Ok(at) => at,
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => { // only one that somebody closed to administrators
                aside(dir)?;
                continue;
            }
            Err(e) => return Err(e),
        };
        let (ours, closed_already) = owner(&at)?;
        if !is_plain_dir(&at)? || (closed && !ours) {
            drop(at);
            aside(dir)?;
            continue;
        }
        if ours && (closed_already || !closed) { return Ok(()); }
        // before, because a folder that has its rights is not looked at again; after, for what came in between
        if closed { sweep(dir)?; }
        rights.give(&at)?;
        return if closed { sweep(dir) } else { Ok(()) };
    }
    Err(io::ErrorKind::PermissionDenied.into())
}

/// Of a link this opens the link itself.
fn open(path: &Path, rights: u32) -> io::Result<File> {
    OpenOptions::new().access_mode(rights).share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE).custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).open(path)
}

fn is_plain_dir(at: &File) -> io::Result<bool> {
    Ok(at.metadata()?.file_attributes() & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) == FILE_ATTRIBUTE_DIRECTORY)
}

/// A rename does not follow a link, and nothing of somebody else is lost.
fn aside(path: &Path) -> io::Result<()> {
    let mut to = path.as_os_str().to_owned();
    to.push(format!(".old-{}", crate::install::now_secs()));
    std::fs::rename(path, to)
}

/// While everybody could still add files: what is not from an administrator, and every link, gets another name. An error when one cannot,
/// because somebody holds it open: the folder is not to be used then.
fn sweep(dir: &Path) -> io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let link = e.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0;
        if !e.file_name().to_string_lossy().contains(".old-") && (link || !is_from_admin(&e.path())) { aside(&e.path())?; }
    }
    Ok(())
}

/// Administrators, SYSTEM, or the account "Administrator", which makes files in its own name.
fn is_ours(sid: &str) -> bool {
    matches!(sid, "S-1-5-32-544" | "S-1-5-18") || (sid.starts_with("S-1-5-21-") && sid.ends_with("-500"))
}

/// Is it from an administrator, and do the rights of %ProgramData% no longer count here?
fn owner(at: &File) -> io::Result<(bool, bool)> {
    unsafe {
        let (mut who, mut sd) = (null_mut(), null_mut());
        let e = GetSecurityInfo(at.as_raw_handle(), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION, &mut who, null_mut(), null_mut(), null_mut(), &mut sd);
        if e != 0 { return Err(io::Error::from_raw_os_error(e as i32)); }
        let (mut control, mut version) = (0, 0);
        GetSecurityDescriptorControl(sd, &mut control, &mut version);
        let is = (is_ours(&name(who)), control & SE_DACL_PROTECTED != 0);
        LocalFree(sd);
        Ok(is)
    }
}

struct Rights(PSECURITY_DESCRIPTOR);
impl Rights {
    fn new(text: &str) -> io::Result<Self> {
        let mut sd = null_mut();
        let ok = unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(text.encode_utf16().chain([0]).collect::<Vec<u16>>().as_ptr(), SDDL_REVISION_1, &mut sd, null_mut()) };
        if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(Self(sd)) }
    }

    fn make(&self, dir: &Path) -> io::Result<()> {
        let path: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
        let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: self.0, bInheritHandle: 0 };
        if unsafe { CreateDirectoryW(path.as_ptr(), &sa) } == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }

    fn give(&self, at: &File) -> io::Result<()> {
        unsafe {
            let (mut who, mut list, mut a, mut b) = (null_mut(), null_mut(), 0, 0);
            if GetSecurityDescriptorOwner(self.0, &mut who, &mut a) == 0 || GetSecurityDescriptorDacl(self.0, &mut a, &mut list, &mut b) == 0 {
                return Err(io::Error::last_os_error());
            }
            let what = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION;
            match SetSecurityInfo(at.as_raw_handle(), SE_FILE_OBJECT, what, who, null_mut(), list, null()) {
                0 => Ok(()),
                e => Err(io::Error::from_raw_os_error(e as i32)),
            }
        }
    }
}
impl Drop for Rights {
    fn drop(&mut self) {
        unsafe { LocalFree(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("winy-admin-dir-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Says so in the log instead of passing silently: these need administrator rights, which the machines of the build have.
    fn can() -> bool {
        let yes = crate::proc::elevated();
        if !yes { println!("skipped: no administrator rights"); }
        yes
    }

    fn icacls(args: &[&str]) {
        assert!(std::process::Command::new("icacls").args(args).output().unwrap().status.success(), "{args:?}");
    }

    fn state(dir: &Path) -> (bool, bool) {
        owner(&open(dir, READ_CONTROL).unwrap()).unwrap()
    }

    fn others(room: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(room).unwrap().flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().contains(".old-")).collect()
    }

    #[test]
    fn whom_a_folder_may_belong_to() {
        assert!(is_ours("S-1-5-32-544") && is_ours("S-1-5-18") && is_ours("S-1-5-21-1-2-3-500"));
        assert!(!is_ours("S-1-5-21-1-2-3-1001") && !is_ours("S-1-5-32-545") && !is_ours("S-1-1-500") && !is_ours(""));
    }

    #[test]
    fn a_new_folder_is_closed_and_stays_as_it_is() {
        if !can() { return; }
        let room = room("new");
        let dir = room.join("a");
        secure(&dir).unwrap();
        assert_eq!(state(&dir), (true, true));
        std::fs::write(dir.join("removed.txt"), "x").unwrap();
        secure(&dir).unwrap();
        assert!(dir.join("removed.txt").is_file() && others(&room).is_empty());
        std::fs::remove_dir_all(room).unwrap();
    }

    #[test]
    fn a_link_and_a_folder_of_somebody_else_are_moved_aside() {
        if !can() { return; }
        let room = room("foreign");
        let (dir, target) = (room.join("a"), room.join("target"));
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("kept.txt"), "x").unwrap();
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&dir).arg(&target).output().unwrap().status.success());
        secure(&dir).unwrap();
        assert_eq!(state(&dir), (true, true));
        assert!(target.join("kept.txt").is_file() && !dir.join("kept.txt").exists(), "the target was not touched");
        assert!(!state(&target).1, "nor its rights");

        let dir = room.join("b");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("undo.txt"), "x").unwrap();
        icacls(&[&dir.to_string_lossy(), "/setowner", "*S-1-5-32-545", "/Q"]);
        secure(&dir).unwrap();
        assert_eq!(state(&dir), (true, true));
        assert!(!dir.join("undo.txt").exists(), "what somebody else wrote is not read");
        assert_eq!(others(&room).len(), 2);
        std::fs::remove_dir_all(room).unwrap();
    }

    #[test]
    fn an_open_folder_of_an_administrator_is_closed_and_swept() {
        if !can() { return; }
        let room = room("open");
        let dir = room.join("a");
        std::fs::create_dir_all(&dir).unwrap();
        icacls(&[&dir.to_string_lossy(), "/setowner", "*S-1-5-32-544", "/Q"]);
        for f in ["ours.txt", "theirs.txt"] { std::fs::write(dir.join(f), "x").unwrap(); }
        icacls(&[&dir.join("ours.txt").to_string_lossy(), "/setowner", "*S-1-5-32-544", "/Q"]);
        icacls(&[&dir.join("theirs.txt").to_string_lossy(), "/setowner", "*S-1-5-32-545", "/Q"]);
        secure(&dir).unwrap();
        assert_eq!(state(&dir), (true, true));
        assert!(dir.join("ours.txt").is_file() && !dir.join("theirs.txt").exists());
        assert_eq!(others(&dir).len(), 1, "nothing is lost");
        std::fs::remove_dir_all(room).unwrap();
    }

    #[test]
    fn what_somebody_holds_open_keeps_the_folder_from_being_used() {
        if !can() { return; }
        let room = room("held");
        let dir = room.join("a");
        std::fs::create_dir_all(&dir).unwrap();
        icacls(&[&dir.to_string_lossy(), "/setowner", "*S-1-5-32-544", "/Q"]);
        let file = dir.join("removed.txt");
        std::fs::write(&file, "x").unwrap();
        icacls(&[&file.to_string_lossy(), "/setowner", "*S-1-5-32-545", "/Q"]);
        let held = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&file).unwrap();
        for _ in 0..2 { assert!(secure(&dir).is_err(), "the second time as well"); }
        drop(held);
        secure(&dir).unwrap();
        assert!(!file.exists() && state(&dir).1);
        std::fs::remove_dir_all(room).unwrap();
    }

    #[test]
    fn shared_settings_keep_what_is_in_them() {
        if !can() { return; }
        let room = room("shared");
        let dir = room.join("a");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("style.txt"), "mac").unwrap();
        icacls(&[&dir.to_string_lossy(), "/setowner", "*S-1-5-32-545", "/Q"]);
        share(&dir).unwrap();
        assert!(state(&dir).0 && dir.join("style.txt").is_file() && others(&room).is_empty());
        assert!(is_from_admin(&dir.join("about.txt")), "never empty, so nobody can turn it into a link");
        share(&dir).unwrap();
        assert!(others(&dir).is_empty());
        std::fs::remove_dir_all(room).unwrap();
    }
}
