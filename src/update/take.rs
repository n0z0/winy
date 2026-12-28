//! `Winy.exe autoupdate take`: a downloaded copy puts itself in the place of the installed one, which could not download it.
//! install.ps1 has checked its signature and hash before. As with every update nothing new is installed and no setting is changed.
use super::*;

pub(crate) fn autoupdate_take() -> Result<String, String> {
    let (me, installed) = (env::current_exe().map_err(|e| e.to_string())?, self_exe());
    if !installed.is_file() {
        return Err(format!("{}: not installed", installed.display()));
    }
    let recorded = fs::read_to_string(version_file()).unwrap_or_default();
    if marker_outdated(current(), &recorded) {
        return Err(tf!("{}: релиз старше установленного, отказ", "{}: older than the installed release, refused", ja: "{}: インストール済みのリリースより古いため拒否しました", pt: "{}: mais antiga que a versão instalada, recusada", zh: "{}：比已安装的版本旧，已拒绝", es: "{}: es anterior a la versión instalada, rechazada", de: "{}: Version älter als die installierte, abgelehnt", fr: "{} : version antérieure à celle installée, mise à jour refusée", tr: "{}: kurulu sürümden eski; reddedildi", tw: "{}：版本舊於目前已安裝的發行版本，已拒絕", uk: "{}: реліз старіший за встановлений, відмова", id: "{}: lebih lama dari rilis yang terpasang, ditolak", current()));
    }
    let Some(lock) = UpdateLock::acquire() else {
        return Err(t!("обновление уже выполняется", "autoupdate: already running", ja: "自動更新: 実行中です", pt: "autoupdate: já em execução", zh: "自动更新：正在运行", es: "actualización automática: ya está en ejecución", tw: "自動更新：正在執行中", uk: "автооновлення: уже виконується", id: "autoupdate: sudah berjalan").into());
    };
    sweep();
    if me.canonicalize().ok() != installed.canonicalize().ok() {
        swap::swap_all(&me, &[installed])?; // renamed aside, not overwritten: its window may be open
    }
    fs::write(version_file(), current()).map_err(|e| format!("version.txt: {e}"))?;
    sync_arp_version(current());
    drop(lock);
    log(&format!("autoupdate: {} put in from a downloaded copy", current()));
    let r = run_self_apply(); // from its place in Program Files it brings the installed programs up to date
    match &r {
        Ok(m) => {
            mark_notified(current());
            save_state(None, if m.is_empty() { "Up to date" } else { m });
        }
        Err(e) => log(&format!("autoupdate: ERROR {e}")),
    }
    r
}
