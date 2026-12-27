//! Lending the PC: an account of its own for somebody else, which can do everything except read the office folders. Only the folders
//! are closed to it; internet, printing, downloads and its own files are those of an ordinary Windows account.
mod account;
mod acl;
#[path = "folders.rs"]
pub(crate) mod folders;
use super::*;

pub(crate) const NAME: &str = "Pinjam";
/// `sid`: the account that Winy made; `folders`: the office folders, separated by "|" (no path can contain it).
const STATE: &str = r"HKLM\SOFTWARE\Winy\lend";

pub(crate) fn chosen() -> Vec<String> {
    i18n::reg::get_text(STATE, "folders").unwrap_or_default().split('|').filter(|s| !s.is_empty()).map(String::from).collect()
}

fn our_sid() -> Option<String> {
    i18n::reg::get_text(STATE, "sid").filter(|s| s.starts_with("S-1-5-21-"))
}

fn keep(name: &str, value: &str) -> Result<(), String> {
    run("reg", &["add", STATE, "/v", name, "/t", "REG_SZ", "/d", value, "/f"])
}

/// Folders that every account needs.
fn system_folders() -> Vec<String> {
    ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramData", "PUBLIC"].iter().filter_map(|v| std::env::var(v).ok()).collect()
}

fn check(typed: &str) -> Result<String, String> {
    let p = folders::clean(typed).ok_or_else(|| format!("{typed}: not a folder on a drive of this PC"))?;
    if folders::needed_by_windows(&p, &system_folders()) {
        return Err(format!("{p}: Windows needs this folder for every account"));
    }
    if !Path::new(&p).is_dir() {
        return Err(format!("{p}: there is no such folder"));
    }
    if !acl::keeps_permissions(Path::new(&p)) {
        return Err(format!("{p}: this drive cannot keep a folder from an account (it is not NTFS)"));
    }
    Ok(p)
}

/// `lend on <folder>…`: the account and the office folders. Folders that are no longer among them are opened again.
pub(crate) fn on(typed: &[&str]) -> Result<String, String> {
    let list = folders::outermost(typed.iter().map(|t| check(t)).collect::<Result<_, _>>()?);
    if list.is_empty() {
        return Err("no folder was named".into());
    }
    acl::rights();
    let (text, password) = account::create(our_sid().as_deref())?;
    keep("sid", &text)?;
    let sid = acl::Sid::parse(&text).ok_or("the account has no valid SID")?;
    for gone in chosen().iter().filter(|c| !list.iter().any(|l| folders::inside(c, l))) {
        if Path::new(gone).is_dir() {
            acl::reopen(Path::new(gone), &sid)?;
        }
    }
    keep("folders", &list.join("|"))?;
    let n = close_all()?;
    let sign_in = password.map_or(String::new(), |p| format!(". The rules of this PC demand a password, it is {p}"));
    Ok(format!("{NAME}: {} folders closed, {n} entries{sign_in}", list.len()))
}

/// Looks at every file again: something may have been moved in. Must succeed before the PC is handed over.
pub(crate) fn close_all() -> Result<usize, String> {
    let sid = our_sid().and_then(|s| acl::Sid::parse(&s)).ok_or("lending is not set up")?;
    acl::rights();
    let mut n = 0;
    for f in chosen() {
        let p = Path::new(&f);
        // a drive that is not plugged in cannot be read by anybody
        if p.is_dir() {
            n += acl::close(p, &sid)?;
        }
    }
    Ok(n)
}

/// `lend off`: the folders get their permissions back, and nobody can sign in to the account. Its own files stay.
pub(crate) fn off() -> Result<String, String> {
    let Some(text) = our_sid() else { return Ok("lending is not set up".into()) };
    let sid = acl::Sid::parse(&text).ok_or("the account has no valid SID")?;
    acl::rights();
    if account::sid_of(NAME).is_some_and(|s| sid::sid_text(&s) == text) {
        account::enable(false)?;
    }
    for f in chosen() {
        let p = Path::new(&f);
        if p.is_dir() {
            acl::reopen(p, &sid)?;
        }
    }
    keep("folders", "")?;
    Ok(format!("{NAME}: the folders are as before, the account is off and keeps its files"))
}
