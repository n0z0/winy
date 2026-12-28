//! After an update: programs that still run the old version are started again. When, says plan.rs. The hourly task runs as SYSTEM
//! in a session without a desktop, so it starts `Winy.exe autoupdate refresh` on the desktop of everybody who is signed in, also
//! as SYSTEM (an employee's own account could neither end the bar nor the search). That one has no window and only asks: every
//! program is asked the way Windows asks at a sign-out, and one that says no, because something in it is not saved, stays.
use super::{plan::{Kind, kind, restart_now}, *};
use i18n::install::{agrees, arguments_of, is_fullscreen_or_busy, now_secs, opens_again, running_programs};

/// Nobody has touched the PC for this long.
const AWAY_MS: u32 = 10 * 60 * 1000;

fn stale() -> Vec<(u32, PathBuf)> {
    running_programs().into_iter().filter(|p| p.3 && p.0 != std::process::id()).map(|p| (p.0, p.1)).collect()
}

/// From the hourly task, after its check.
pub(super) fn after_update() {
    if !in_service_session() {
        return;
    }
    if stale().is_empty() {
        held::Deadline::clear(&home());
        return;
    }
    // the search runs here, not on anybody's desktop
    let _ = refresh_programs(false);
    let deadline = held::Deadline::read(&home());
    let due = deadline.as_ref().is_some_and(|d| now_secs() >= d.due);
    for id in session::signed_in() {
        session::run_as_system(id, &self_exe(), if due { "autoupdate refresh due" } else { "autoupdate refresh" });
    }
    let left = stale();
    let Some(mut d) = deadline else { return };
    if left.is_empty() {
        held::Deadline::clear(&home());
        return;
    }
    let names = names(&left);
    if due {
        // asked and refused: again in an hour. Closing it all the same would throw somebody's work away
        event(Event::StillOld, &format!("Critical update {}: still running an older version after the deadline: {names}", d.version));
    } else if d.warn_now(now_secs()) {
        if d.told == 0 {
            event(Event::Critical, &format!("Critical update {} is installed. These still run an older version and will be closed in {} h: {names}", d.version, hours_left(&d)));
        }
        session::signed_in().into_iter().for_each(|id| session::message(id, "Winy", &warning(hours_left(&d))));
        d.told += 1;
        d.write(&home());
    }
}

fn hours_left(d: &held::Deadline) -> u64 {
    d.due.saturating_sub(now_secs()).div_ceil(3600)
}

fn names(list: &[(u32, PathBuf)]) -> String {
    let mut v: Vec<String> = list.iter().filter_map(|p| Some(p.1.file_name()?.to_string_lossy().into_owned())).collect();
    v.sort();
    v.dedup();
    v.join(", ")
}

fn warning(hours: u64) -> String {
    tf!(
        "Установлено важное исправление безопасности. Открытые программы Winy будут перезапущены примерно через {hours} ч. Сохраните свою работу.",
        "An important security fix is installed. Winy programs that are open will be restarted in about {hours} h. Please save your work.",
        ja: "重要なセキュリティ修正をインストールしました。開いている Winy のプログラムは約 {hours} 時間後に再起動します。作業を保存してください。",
        pt: "Uma correção de segurança importante foi instalada. Os programas do Winy abertos serão reiniciados em cerca de {hours} h. Salve seu trabalho.",
        zh: "已安装重要的安全修复。打开的 Winy 程序将在约 {hours} 小时后重新启动。请保存您的工作。",
        es: "Se instaló una corrección de seguridad importante. Los programas de Winy abiertos se reiniciarán en unas {hours} h. Guarde su trabajo.",
        de: "Eine wichtige Sicherheitskorrektur ist installiert. Offene Winy-Programme werden in etwa {hours} Std. neu gestartet. Bitte speichern Sie Ihre Arbeit.",
        fr: "Un correctif de sécurité important est installé. Les programmes Winy ouverts redémarreront dans environ {hours} h. Enregistrez votre travail.",
        tr: "Önemli bir güvenlik düzeltmesi yüklendi. Açık Winy programları yaklaşık {hours} saat içinde yeniden başlatılacak. Lütfen çalışmanızı kaydedin.",
        tw: "已安裝重要的安全性修正。開啟中的 Winy 程式將在約 {hours} 小時後重新啟動。請儲存您的工作。",
        ko: "중요한 보안 수정이 설치되었습니다. 열려 있는 Winy 프로그램은 약 {hours}시간 후 다시 시작됩니다. 작업을 저장하세요.",
        uk: "Встановлено важливе виправлення безпеки. Відкриті програми Winy буде перезапущено приблизно за {hours} год. Збережіть свою роботу.", id: "Perbaikan keamanan penting sudah terpasang. Program Winy yang terbuka akan dimulai ulang sekitar {hours} jam lagi. Simpan pekerjaan Anda."
    )
}

fn away() -> bool {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let idle = unsafe { GetLastInputInfo(&mut i) != 0 && windows_sys::Win32::System::SystemInformation::GetTickCount().wrapping_sub(i.dwTime) >= AWAY_MS };
    idle && !is_fullscreen_or_busy() // a film needs no hand on the mouse
}

/// `autoupdate refresh [due]`, on the desktop it is about.
pub(crate) fn refresh_programs(due: bool) -> Result<String, String> {
    // in the session of the services there is nobody who could be away: only services are started again there
    let (here, away) = (session::of(std::process::id()), !in_service_session() && away());
    let (mut tasks, mut open, mut done, mut refused): (Vec<&str>, Vec<(PathBuf, String)>, Vec<String>, Vec<String>) = Default::default();
    // the shell first: it starts the desktop and the bar again when they go
    let mut list: Vec<_> = stale().into_iter().filter(|p| session::of(p.0) == here).collect();
    list.sort_by_key(|p| !p.1.ends_with("winy-shell.exe"));
    for (pid, exe) in list {
        let name = exe.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        let args = arguments_of(pid);
        let kind = kind(&name, args.split(' ').next() == Some("--desktop"));
        if !restart_now(kind, away, due) {
            continue;
        }
        if kind != Kind::Service && !agrees(pid) {
            refused.push(name);
            continue;
        }
        i18n::proc::kill(pid);
        match name.as_str() {
            "winy-search.exe" => tasks.push("rs-search-"),
            "topbar.exe" => tasks.push("topbar"),
            "reshell.exe" => tasks.push("reshell"),
            "winy-launcher.exe" => tasks.push("rs-launcher"),
            "winy-shell.exe" | "winy-explorer.exe" if kind == Kind::Shell => tasks.push("rs-overlay"),
            // wintools.exe without the name of a tool would only show its help
            _ if !opens_again(&name, &args) => {}
            _ => open.push((exe, args)),
        }
        done.push(name);
    }
    thread::sleep(std::time::Duration::from_millis(300));
    tasks.sort();
    tasks.dedup();
    for t in tasks {
        let started = if t.ends_with('-') { crate::task::run_prefix(t) > 0 } else { crate::task::run(t).is_ok() };
        if !started {
            log(&format!("autoupdate refresh: {t} did not start again, it will at the next sign-in"));
        }
    }
    // Winypad comes back with its texts; a program that Windows does not let the person start just like that stays closed
    open.iter().for_each(|(exe, args)| session::run_as_user(exe, args));
    if !refused.is_empty() {
        log(&format!("autoupdate refresh: not closed, something in them is not saved: {}", refused.join(", ")));
    }
    if !done.is_empty() {
        log(&format!("autoupdate refresh: started again: {}", done.join(", ")));
    }
    Ok(String::new())
}
