//! Lending the PC: an account of its own for somebody else, which can do everything except read the office folders. Only the folders
//! are closed to it; internet, printing, downloads and its own files are those of an ordinary Windows account.
mod account;
mod acl;
mod handover;
#[path = "folders.rs"]
pub(crate) mod folders;
use super::*;
pub(crate) use i18n::lend::folders as chosen;
/// In the key: `sid`, the account that Winy made; `folders`, separated by "|" (no path can contain it); `password`; `failure`.
use i18n::lend::{NAME, STATE};

/// Runs as SYSTEM and changes the account; the bar starts it by way of `lend enter`.
const TASK: &str = "Winy-lend";
/// Starts the button that leads back when somebody signs in to the account for lending, as that account.
const BACK: &str = "Winy-lend-back";

/// Whether the question of the installer has been answered, or the folders were named in Settings.
pub(crate) fn asked() -> bool {
    our_sid().is_some() || i18n::reg::get_text(STATE, "asked").is_some()
}

pub(crate) fn answered() {
    soft("lend", keep("asked", "1"));
}

/// Whether the question on the desktop (`notify_ui::question`) is still to come. Who gets Winy by updates never sees the installer's.
pub(crate) fn question_due() -> bool {
    !asked() && chosen().is_empty() && i18n::install::settings_installed() && i18n::reg::get_text(STATE, "offered").is_none()
}

/// It has been on the screen: once is enough, whatever the answer was.
pub(crate) fn offered() {
    soft("lend", keep("offered", "1"));
}

fn our_sid() -> Option<String> {
    i18n::reg::get_text(STATE, "sid").filter(|s| s.starts_with("S-1-5-21-"))
}

fn keep(name: &str, value: &str) -> Result<(), String> {
    run("reg", &["add", STATE, "/v", name, "/t", "REG_SZ", "/d", value, "/f"])
}

fn check(typed: &str) -> Result<String, String> {
    let p = folders::clean(typed).ok_or_else(|| tf!("{typed}: это не папка на диске этого компьютера", "{typed}: not a folder on a drive of this PC", ja: "{typed}: この PC のドライブにあるフォルダーではありません", pt: "{typed}: não é uma pasta em uma unidade deste PC", zh: "{typed}：不是本机驱动器上的文件夹", es: "{typed}: no es una carpeta de una unidad de este PC", de: "{typed}: kein Ordner auf einem Laufwerk dieses PCs", fr: "{typed} : ce n’est pas un dossier d’un lecteur de ce PC", tr: "{typed}: bu bilgisayarın sürücüsünde bir klasör değil", tw: "{typed}：不是本機磁碟機上的資料夾", ko: "{typed}: 이 PC 드라이브의 폴더가 아닙니다", uk: "{typed}: це не тека на диску цього комп’ютера", id: "{typed}: bukan folder di drive laptop ini"))?;
    if i18n::lend::needed_by_windows(&p, &i18n::lend::system_folders()) {
        return Err(tf!("{p}: эта папка нужна Windows для всех учётных записей", "{p}: Windows needs this folder for every account", ja: "{p}: Windows がすべてのアカウントで使うフォルダーです", pt: "{p}: o Windows precisa desta pasta para todas as contas", zh: "{p}：Windows 的所有帐户都需要此文件夹", es: "{p}: Windows necesita esta carpeta para todas las cuentas", de: "{p}: Windows braucht diesen Ordner für alle Konten", fr: "{p} : Windows a besoin de ce dossier pour tous les comptes", tr: "{p}: Windows bu klasöre her hesap için gerek duyar", tw: "{p}：Windows 的所有帳戶都需要此資料夾", ko: "{p}: Windows가 모든 계정에 필요로 하는 폴더입니다", uk: "{p}: ця тека потрібна Windows для всіх облікових записів", id: "{p}: folder ini dibutuhkan Windows untuk semua akun"));
    }
    if !Path::new(&p).is_dir() {
        return Err(tf!("{p}: такой папки нет", "{p}: there is no such folder", ja: "{p}: フォルダーがありません", pt: "{p}: esta pasta não existe", zh: "{p}：没有此文件夹", es: "{p}: no existe esa carpeta", de: "{p}: diesen Ordner gibt es nicht", fr: "{p} : ce dossier n’existe pas", tr: "{p}: böyle bir klasör yok", tw: "{p}：沒有此資料夾", ko: "{p}: 폴더가 없습니다", uk: "{p}: такої теки немає", id: "{p}: folder ini tidak ada"));
    }
    if !acl::keeps_permissions(Path::new(&p)) {
        return Err(tf!("{p}: на этом диске папку нельзя закрыть (не NTFS)", "{p}: this drive cannot keep a folder from an account (it is not NTFS)", ja: "{p}: このドライブではフォルダーを保護できません (NTFS ではありません)", pt: "{p}: esta unidade não permite fechar uma pasta (não é NTFS)", zh: "{p}：此驱动器无法保护文件夹（不是 NTFS）", es: "{p}: esta unidad no permite cerrar una carpeta (no es NTFS)", de: "{p}: auf diesem Laufwerk lässt sich kein Ordner schützen (kein NTFS)", fr: "{p} : ce lecteur ne permet pas de fermer un dossier (pas NTFS)", tr: "{p}: bu sürücüde klasör kapatılamaz (NTFS değil)", tw: "{p}：此磁碟機無法保護資料夾（不是 NTFS）", ko: "{p}: 이 드라이브에서는 폴더를 보호할 수 없습니다(NTFS 아님)", uk: "{p}: на цьому диску теку не можна закрити (не NTFS)", id: "{p}: folder di drive ini tidak bisa ditutup (bukan NTFS)"));
    }
    Ok(p)
}

/// `lend on <folder>…`: the account and the office folders. Folders that are no longer among them are opened again.
pub(crate) fn on(typed: &[&str]) -> Result<String, String> {
    let r = set_up(typed);
    // Settings starts this with administrator rights and cannot read what it says
    let _ = keep("failure", r.as_ref().err().map_or("", |e| e));
    i18n::notices::tell(); // the bar shows its mark and begins to answer the browsers
    r
}

fn set_up(typed: &[&str]) -> Result<String, String> {
    let list = folders::outermost(typed.iter().map(|t| check(t)).collect::<Result<_, _>>()?);
    if list.is_empty() {
        return Err("no folder was named".into());
    }
    acl::rights();
    let (text, password) = account::create(our_sid().as_deref())?;
    keep("sid", &text)?;
    if let Some(p) = &password {
        keep("password", p)?;
    }
    let sid = acl::Sid::parse(&text).ok_or("the account has no valid SID")?;
    for gone in chosen().iter().filter(|c| !list.iter().any(|l| folders::inside(c, l))) {
        if Path::new(gone).is_dir() {
            acl::reopen(Path::new(gone), &sid)?;
        }
    }
    keep("folders", &list.join("|"))?;
    let n = close_all()?;
    let exe = if i18n::install::self_exe().is_file() { i18n::install::self_exe() } else { env::current_exe().map_err(|e| e.to_string())? };
    crate::task::Task { name: TASK, exe: &exe, args: "lend switch", user: None, highest: true, when: crate::task::When::OnDemand }.register()?;
    soft("the way back", account::way_back(&text));
    soft("the way back", account::button(&text));
    browsers();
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

/// The browsers that can ask Winy before an upload do so while there are office folders, and a bar that answers them.
pub(crate) fn browsers() {
    let on = !chosen().is_empty() && PLUGINS.iter().any(|p| p.name == "topbar" && (p.installed)());
    soft("Firefox", i18n::office_check::firefox::set(on));
    soft("Edge, Chrome", i18n::office_check::chromium::set(on, &bar_dir().join("winy-office.exe")));
}

/// `lend sites <site>…`: where office documents may go. Without one: nowhere.
pub(crate) fn sites(typed: &[&str]) -> Result<String, String> {
    let list = typed.iter().map(|t| i18n::upload_guard::domain(t).ok_or_else(|| format!("{t}: not a site"))).collect::<Result<Vec<_>, _>>()?;
    keep("sites", &list.join("|"))?;
    Ok(format!("{} sites", list.len()))
}

/// `lend enter`: what a click on the bar does. The PC is not handed over when a file could still be read.
pub(crate) fn enter() -> Result<String, String> {
    if chosen().is_empty() {
        return Err("lending is not set up".into());
    }
    if handover::forbidden() {
        return Err(t!("Правило этого компьютера запрещает смену учётной записи", "A rule of this PC does not allow to change the account", ja: "この PC の規則でアカウントの切り替えが禁止されています", pt: "Uma regra deste PC não permite trocar de conta", zh: "本机规则不允许切换帐户", es: "Una regla de este PC no permite cambiar de cuenta", de: "Eine Regel dieses PCs verbietet den Kontowechsel", fr: "Une règle de ce PC interdit de changer de compte", tr: "Bu bilgisayarın bir kuralı hesap değiştirmeye izin vermiyor", tw: "本機規則不允許切換帳戶", ko: "이 PC의 규칙이 계정 전환을 허용하지 않습니다", uk: "Правило цього комп’ютера забороняє зміну облікового запису", id: "Aturan laptop ini tidak mengizinkan pindah akun").into());
    }
    let n = close_all()?;
    if let Some(sid) = our_sid() {
        soft("the way back", account::way_back(&sid)); // both may be from before there was a button
        soft("the way back", account::button(&sid));
    }
    crate::task::run(TASK)?;
    Ok(format!("{n} entries were missing"))
}

/// `lend switch`, in the task.
pub(crate) fn switch() -> Result<String, String> {
    let r = our_sid().ok_or_else(|| "lending is not set up".to_string()).and_then(|s| handover::change(&s));
    log(&format!("lend: {}", r.as_ref().unwrap_or_else(|e| e)));
    r
}

/// Every hour: what was moved in while the PC is lent.
pub(crate) fn keep_closed() {
    browsers();
    if !chosen().is_empty() {
        if let Err(e) = close_all() {
            log(&format!("lend: {e}"));
        }
    }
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
    keep("failure", "")?;
    let _ = crate::task::delete(TASK);
    let _ = crate::task::stop(BACK);
    let _ = crate::task::delete(BACK);
    browsers();
    i18n::notices::tell(); // the mark goes
    Ok(format!("{NAME}: the folders are as before, the account is off and keeps its files"))
}
