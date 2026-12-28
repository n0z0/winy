//! The Windows account for lending: local, no administrator, without a password. Windows lets an account without one sign in only at
//! the PC itself, not over the network. Where the rules of the PC demand a password (often on a PC of a company) it gets one, which
//! is shown to the person who lends.
use super::*;
use windows_sys::Win32::NetworkManagement::NetManagement::*;
use windows_sys::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
use windows_sys::Win32::UI::Shell::CreateProfile;
use windows_sys::Win32::Security::{LookupAccountNameW, LookupAccountSidW, PSID};

const USERS: &str = "S-1-5-32-545";
const FLAGS: u32 = UF_SCRIPT | UF_NORMAL_ACCOUNT | UF_DONT_EXPIRE_PASSWD | UF_PASSWD_CANT_CHANGE | UF_PASSWD_NOTREQD;

/// SID of a local account.
pub(super) fn sid_of(name: &str) -> Option<Vec<u8>> {
    let (mut sid, mut n) = (vec![0u8; 68], 68u32);
    let (mut domain, mut d, mut kind) = ([0u16; 256], 256u32, 0);
    // with the name of the PC: a person of the same name in the domain of a company is somebody else
    let full = wide(&format!("{}\\{name}", std::env::var("COMPUTERNAME").unwrap_or_default()));
    let ok = unsafe { LookupAccountNameW(null(), full.as_ptr(), sid.as_mut_ptr().cast(), &mut n, domain.as_mut_ptr(), &mut d, &mut kind) } != 0;
    ok.then(|| {
        sid.truncate(n as usize);
        sid
    })
}

/// The name of a built-in group in the language of this Windows ("Users", "Benutzer").
fn group(sid: &str) -> Option<String> {
    let sid = acl::Sid::parse(sid)?;
    let (mut name, mut n) = ([0u16; 256], 256u32);
    let (mut domain, mut d, mut kind) = ([0u16; 256], 256u32, 0);
    let ok = unsafe { LookupAccountSidW(null(), sid.ptr() as PSID, name.as_mut_ptr(), &mut n, domain.as_mut_ptr(), &mut d, &mut kind) } != 0;
    ok.then(|| String::from_utf16_lossy(&name[..n as usize]))
}

/// Fourteen characters without those that look alike, with everything that password rules ask for.
fn password() -> Result<String, String> {
    const FROM: &[u8; 32] = b"abcdefghjkmnpqrstuvwxyz23456789K";
    let mut b = [0u8; 8];
    let e = unsafe { BCryptGenRandom(null_mut(), b.as_mut_ptr(), b.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if e != 0 {
        return Err(format!("no random numbers: error {e}"));
    }
    let s: String = b.iter().map(|x| FROM[(x % 32) as usize] as char).collect();
    Ok(format!("W7-{}-{}", &s[..4], &s[4..]))
}

/// Makes the account, or takes the one that Winy made before. Returns its SID, and the password when it had to get one.
pub(super) fn create(ours: Option<&str>) -> Result<(String, Option<String>), String> {
    if let Some(have) = sid_of(NAME) {
        let have = sid::sid_text(&have);
        // somebody's own account of this name is not ours to change
        return if ours == Some(&have) { enable(true).map(|()| (have, None)) } else { Err(format!("there is already an account \"{NAME}\" that Winy did not make")) };
    }
    const PASSWORD_RULES: u32 = 2245; // NERR_PasswordTooShort: also "not complex enough"
    let mut given = None;
    let mut e = add("");
    if e == PASSWORD_RULES {
        let p = password()?;
        e = add(&p);
        given = Some(p);
    }
    if e != 0 {
        return Err(format!("account {NAME}: error {e}"));
    }
    let made = sid_of(NAME).ok_or_else(|| format!("account {NAME} has no SID")).and_then(|s| join(&s).map(|()| sid::sid_text(&s)));
    if made.is_err() {
        unsafe { NetUserDel(null(), wide(NAME).as_ptr()) };
    }
    Ok((made?, given))
}

fn add(password: &str) -> u32 {
    let (mut name, mut pass) = (wide(NAME), wide(password));
    let mut note = wide("Winy: for lending this PC. It cannot read the office folders");
    let mut user = USER_INFO_1 {
        usri1_name: name.as_mut_ptr(),
        usri1_password: pass.as_mut_ptr(),
        usri1_password_age: 0,
        usri1_priv: USER_PRIV_USER,
        usri1_home_dir: null_mut(),
        usri1_comment: note.as_mut_ptr(),
        usri1_flags: FLAGS,
        usri1_script_path: null_mut(),
    };
    let mut at = 0;
    unsafe { NetUserAdd(null(), 1, (&raw mut user).cast(), &mut at) }
}

/// Into the group of ordinary users: without it Windows does not let the account sign in.
fn join(account: &[u8]) -> Result<(), String> {
    const ALREADY: u32 = 1378; // ERROR_MEMBER_IN_ALIAS
    let g = group(USERS).ok_or("the group Users was not found")?;
    let me = LOCALGROUP_MEMBERS_INFO_0 { lgrmi0_sid: account.as_ptr() as PSID };
    match unsafe { NetLocalGroupAddMembers(null(), wide(&g).as_ptr(), 0, (&raw const me).cast(), 1) } {
        0 | ALREADY => Ok(()),
        e => Err(format!("account {NAME} in {g}: error {e}")),
    }
}

/// The button that leads back, in the account for lending. Also for who set lending up before there was one.
pub(super) fn button(sid: &str) -> Result<(), String> {
    let exe = bar_dir().join("winy-office.exe");
    if !exe.is_file() {
        return Ok(());
    }
    crate::task::Task { name: BACK, exe: &exe, args: "--back", user: Some(sid), highest: false, when: crate::task::When::Logon }.register()
}

/// Its folders are made now, not at the first sign-in, and on its desktop there is a way back to the person's own account.
pub(super) fn way_back(sid: &str) -> Result<(), String> {
    let mut at = [0u16; 260];
    let made = unsafe { CreateProfile(wide(sid).as_ptr(), wide(NAME).as_ptr(), at.as_mut_ptr(), at.len() as u32) };
    const EXISTS: i32 = 0x8007_00B7_u32 as i32;
    if made < 0 && made != EXISTS {
        return Err(format!("profile of {NAME}: {made:#x}"));
    }
    let list = format!(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList\{sid}");
    let home = i18n::reg::get_text(&list, "ProfileImagePath").ok_or("the account has no profile")?;
    let desktop = PathBuf::from(home).join("Desktop");
    fs::create_dir_all(&desktop).map_err(|e| format!("{}: {e}", desktop.display()))?;
    let name = t!("Вернуть компьютер", "Give the PC back", ja: "PC を返す", pt: "Devolver o PC", zh: "归还电脑", es: "Devolver el PC", de: "PC zurückgeben", fr: "Rendre le PC", tr: "Bilgisayarı geri ver", tw: "歸還電腦", ko: "PC 돌려주기", uk: "Повернути комп’ютер", id: "Kembalikan laptop");
    let lnk = desktop.join(format!("{name}.lnk"));
    let ours = bar_dir().join("winy-office.exe");
    if ours.is_file() {
        return shortcut(&lnk, &ours, "--leave");
    }
    let rundll = winy_common::launch::system_program("rundll32");
    if lnk.is_file() { Ok(()) } else { shortcut(&lnk, Path::new(&rundll), "user32.dll,LockWorkStation") }
}

/// Off: nobody can sign in to it, and what is in it stays.
pub(super) fn enable(on: bool) -> Result<(), String> {
    let mut flags = USER_INFO_1008 { usri1008_flags: FLAGS | if on { 0 } else { UF_ACCOUNTDISABLE } };
    match unsafe { NetUserSetInfo(null(), wide(NAME).as_ptr(), 1008, (&raw mut flags).cast(), null_mut()) } {
        0 => Ok(()),
        e => Err(format!("account {NAME}: error {e}")),
    }
}
