//! Winy's own updates on the bar: a mark in the tray while a newer version waits, goes in, or programs still run the old one. A click
//! does all of it, `Winy.exe autoupdate all`; its window tells how far it is. A right-click, or Winy's line in the bar's menu, lists
//! what else there is.
use super::*;
use std::os::windows::process::CommandExt;
use std::sync::Mutex;
use std::time::SystemTime;
use winy_common::install::{self, Phase, Status};

pub(crate) const KEY: &str = "winy-update";
const UID: u32 = 0x5e09;
const SHOWN_MS: u32 = 8_000;
/// What UPDATES says with `lp`, besides the mouse's messages: `NOW` is new, there is something in `SAID`, the work is over.
const LOOKED: isize = 1;
const TELL: isize = 2;
const OVER: isize = 3;

static BUSY: AtomicBool = AtomicBool::new(false);
static SAID: Mutex<Option<String>> = Mutex::new(None);
/// The installed version and how it stands, as the last look found it.
static NOW: Mutex<Option<(String, Status)>> = Mutex::new(None);

thread_local! {
    static STAMP: Cell<Option<[Option<SystemTime>; 4]>> = const { Cell::new(None) };
    /// What the mark on the bar shows.
    static SHOWN: RefCell<Option<Status>> = const { RefCell::new(None) };
}

fn now() -> (String, Status) {
    NOW.lock().unwrap().clone().unwrap_or_else(|| (install::installed_version().unwrap_or_default(), Status::Unknown))
}

/// Whether there is something to show on the bar.
fn waits(s: &Status) -> bool {
    matches!(s, Status::Updating(_) | Status::Restart(_) | Status::Available(_))
}

/// Every few seconds: the dates of four small files. Only when one is new, or while the mark is up (a program may have been closed),
/// it looks at what is running, on a thread.
pub(crate) fn poll(bar: HWND) {
    let stamp = Some(install::state_stamp());
    let up = SHOWN.with_borrow(Option::is_some) && TICK.get().is_multiple_of(30);
    if STAMP.replace(stamp) != stamp || up {
        look(bar as isize);
    }
}

fn look(bar: isize) {
    crate::shared::spawn(move || {
        let found = install::has_status().then(install::state);
        *NOW.lock().unwrap() = found;
        unsafe { PostMessageW(bar as HWND, UPDATES, 0, LOOKED) };
    });
}

/// White on green: an arrow up, or three dots while it works.
unsafe fn icon(works: bool) -> HICON {
    sensors::icon_of(|x, y| {
        let head = (-7.0..=0.0).contains(&y) && x.abs() <= (y + 7.0) * 0.95;
        let shaft = x.abs() <= 1.7 && (0.0..=7.0).contains(&y);
        let dots = [-5.6f32, 0.0, 5.6].iter().any(|c| (x - c) * (x - c) + y * y <= 4.4);
        let mark = if works { dots } else { head || shaft };
        (if mark { [255, 255, 255] } else { [30, 132, 73] }, (12.0 - (x * x + y * y).sqrt()).clamp(0.0, 1.0))
    })
}

fn tip(version: &str, s: &Status) -> String {
    let line = install::line_of(version, s);
    match s {
        Status::Available(_) => format!("{line}\n{}", t!("Нажмите: обновить и перезапустить программы. Несохранённое останется открытым", "Click to update and restart the apps. Unsaved work stays open", ja: "クリックすると更新してアプリを再起動します。未保存の作業は開いたままです", pt: "Clique para atualizar e reiniciar os apps. O que não foi salvo continua aberto", zh: "点击即可更新并重启应用。未保存的内容会保持打开", es: "Haz clic para actualizar y reiniciar las aplicaciones. Lo que no se ha guardado sigue abierto", de: "Klicken: aktualisieren und Apps neu starten. Nicht Gespeichertes bleibt offen", fr: "Cliquez pour mettre à jour et redémarrer les applications. Ce qui n’est pas enregistré reste ouvert", tr: "Güncellemek ve uygulamaları yeniden başlatmak için tıklayın. Kaydedilmemiş işler açık kalır", tw: "按一下即可更新並重新啟動應用程式。未儲存的內容會保持開啟", ko: "클릭하면 업데이트하고 앱을 다시 시작합니다. 저장하지 않은 작업은 열린 채로 둡니다", uk: "Натисніть: оновити й перезапустити програми. Незбережене залишиться відкритим", id: "Klik untuk memperbarui dan memulai ulang aplikasi. Yang belum disimpan tetap terbuka")),
        Status::Restart(names) => format!("{line}\n{}\n{}", names.join(", "), t!("Нажмите: перезапустить их. Несохранённое останется открытым", "Click to restart them. Unsaved work stays open", ja: "クリックすると再起動します。未保存の作業は開いたままです", pt: "Clique para reiniciá-los. O que não foi salvo continua aberto", zh: "点击即可重启它们。未保存的内容会保持打开", es: "Haz clic para reiniciarlas. Lo que no se ha guardado sigue abierto", de: "Klicken: neu starten. Nicht Gespeichertes bleibt offen", fr: "Cliquez pour les redémarrer. Ce qui n’est pas enregistré reste ouvert", tr: "Yeniden başlatmak için tıklayın. Kaydedilmemiş işler açık kalır", tw: "按一下即可重新啟動。未儲存的內容會保持開啟", ko: "클릭하면 다시 시작합니다. 저장하지 않은 작업은 열린 채로 둡니다", uk: "Натисніть: перезапустити їх. Незбережене залишиться відкритим", id: "Klik untuk memulai ulang. Yang belum disimpan tetap terbuka")),
        _ => line,
    }
}

/// Puts the mark up, changes it or takes it away.
unsafe fn sync(bar: HWND) {
    let (version, s) = now();
    let want = waits(&s).then_some(s);
    if SHOWN.with_borrow(|x| *x == want) {
        return;
    }
    TAPPS.with_borrow_mut(|t| {
        if let Some(i) = t.iter().position(|x| x.key == KEY) {
            DestroyIcon(t.remove(i).icon);
        }
        if let Some(s) = &want {
            let (pid, works) = (std::process::id(), matches!(s, Status::Updating(_)));
            t.push(TIcon { hwnd: bar, uid: UID, guid: [0; 16], pid, icon: icon(works), cb: UPDATES, ver: 0, hidden: false, standard_tip: false, tip: tip(&version, s), key: KEY.into(), overflow_key: KEY.into() });
        }
    });
    SHOWN.set(want);
    repaint_if_changed(bar, false);
}

unsafe fn tell(bar: HWND, text: String) {
    KillTimer(bar, 2);
    if show_tip(text, tip_cx(&bar_layout(bar), CLOCK), false) {
        SetTimer(bar, 6, SHOWN_MS, None); // timer 6 hides the tip
    }
}

/// Updates and starts the programs again. The bar runs with administrator rights, so nothing asks; one that does not leaves it to the
/// page in Settings, which does.
unsafe fn start(bar: HWND) {
    if !winy_common::proc::elevated() {
        return install::open_update_page();
    }
    if BUSY.swap(true, Relaxed) {
        return;
    }
    if !matches!(now().1, Status::Restart(_) | Status::Updating(_)) {
        tell(bar, t!("Проверяю обновления Winy…", "Checking for Winy updates…", ja: "Winy の更新を確認しています…", pt: "Verificando atualizações da Winy…", zh: "正在检查 Winy 更新…", es: "Buscando actualizaciones de Winy…", de: "Suche nach Winy-Updates …", fr: "Recherche de mises à jour de Winy…", tr: "Winy güncellemeleri denetleniyor…", tw: "正在檢查 Winy 更新…", ko: "Winy 업데이트 확인 중…", uk: "Перевіряю оновлення Winy…", id: "Memeriksa pembaruan Winy…").into());
    }
    let bar = bar as isize;
    crate::shared::spawn(move || {
        let text = work();
        BUSY.store(false, Relaxed);
        let lp = if text.is_some() { TELL } else { OVER };
        *SAID.lock().unwrap() = text;
        unsafe { PostMessageW(bar as HWND, UPDATES, 0, lp) };
        look(bar);
    });
}

/// What the bar still has to say afterwards. None: the window of the update has said it. When the bar itself was started again
/// nobody is left to hear this.
fn work() -> Option<String> {
    let since = install::now_secs();
    let exe = install::self_exe();
    // no pipe: the programs that it starts would keep it open
    let done = Command::new(&exe).args(["autoupdate", "all"]).creation_flags(NO_WINDOW).status();
    let window = install::read_update_progress().is_some_and(|p| p.at >= since && matches!(p.phase, Phase::Done | Phase::Failed));
    match done {
        _ if window => None,
        Ok(s) if s.success() => {
            let (version, s) = install::state();
            Some(install::line_of(&version, &s))
        }
        Ok(_) => Some(install::friendly_update_error(&install::read_update_state().2)),
        Err(e) => Some(install::friendly_update_error(&format!("{}: {e}", exe.display()))),
    }
}

#[derive(Clone, Copy)]
enum Row {
    Go,
    News,
    Page,
}

/// The list at `x` along the bar.
pub(crate) unsafe fn show(x: i32) {
    let (version, s) = now();
    let mut rows = vec![];
    if !BUSY.load(Relaxed) {
        match s {
            Status::Updating(_) => {}
            Status::Restart(_) => rows.push((Row::Go, t!("Перезапустить программы", "Restart the apps now", ja: "アプリを今すぐ再起動", pt: "Reiniciar os apps agora", zh: "立即重启应用", es: "Reiniciar las aplicaciones ahora", de: "Apps jetzt neu starten", fr: "Redémarrer les applications maintenant", tr: "Uygulamaları şimdi yeniden başlat", tw: "立即重新啟動應用程式", ko: "지금 앱 다시 시작", uk: "Перезапустити програми", id: "Mulai ulang aplikasi sekarang"))),
            _ => rows.push((Row::Go, t!("Обновить и перезапустить программы", "Update now and restart the apps", ja: "今すぐ更新してアプリを再起動", pt: "Atualizar agora e reiniciar os apps", zh: "立即更新并重启应用", es: "Actualizar ahora y reiniciar las aplicaciones", de: "Jetzt aktualisieren und Apps neu starten", fr: "Mettre à jour et redémarrer les applications", tr: "Şimdi güncelle ve uygulamaları yeniden başlat", tw: "立即更新並重新啟動應用程式", ko: "지금 업데이트하고 앱 다시 시작", uk: "Оновити й перезапустити програми", id: "Perbarui sekarang dan mulai ulang aplikasi"))),
        }
    }
    rows.push((Row::News, t!("Что нового", "What's new", ja: "新機能", pt: "Novidades", zh: "新增内容", es: "Novedades", de: "Neuerungen", fr: "Nouveautés", tr: "Yenilikler", tw: "新增內容", ko: "새로운 기능", uk: "Що нового", id: "Yang baru")));
    rows.push((Row::Page, t!("Параметры обновления", "Update settings", ja: "更新の設定", pt: "Configurações de atualização", zh: "更新设置", es: "Configuración de actualizaciones", de: "Update-Einstellungen", fr: "Paramètres de mise à jour", tr: "Güncelleme ayarları", tw: "更新設定", ko: "업데이트 설정", uk: "Параметри оновлення", id: "Pengaturan pembaruan")));
    let line = install::line_of(&version, &s);
    let news = match s {
        Status::Available(v) | Status::Updating(v) => v,
        _ => version,
    };
    let kinds: Vec<Row> = rows.iter().map(|r| r.0).collect();
    let items = rows.into_iter().map(|r| fly::MItem::new(r.1)).collect();
    fly::menu(x, Some((null_mut(), "\u{E895}", "Winy".into(), line)), items, move |i| unsafe {
        match kinds.get(i) {
            Some(Row::Go) => start(BAR.load(Relaxed) as HWND),
            // the number comes from a file that anybody may write
            Some(Row::News) if install::parse_ver(&news).is_some() => open(&wide(&format!("{}/tag/{news}", install::RELEASE_BASE))),
            Some(Row::News) => open(&wide(install::RELEASE_BASE)),
            Some(Row::Page) => install::open_update_page(),
            None => {}
        }
    });
}

/// UPDATES: `lp` is LOOKED, TELL, OVER or the mouse's message on the mark.
pub(crate) unsafe fn on_message(bar: HWND, lp: LPARAM) {
    match lp {
        LOOKED => sync(bar),
        OVER => hide_tip(bar),
        TELL => {
            if let Some(text) = SAID.lock().unwrap().take() {
                tell(bar, text);
            }
        }
        _ if lp as u32 == WM_LBUTTONUP => {
            hide_tip(bar);
            if matches!(now().1, Status::Updating(_)) { open_list() } else { start(bar) }
        }
        _ if lp as u32 == WM_RBUTTONUP => {
            hide_tip(bar);
            open_list();
        }
        _ => {}
    }
}

/// The list where the pointer is.
unsafe fn open_list() {
    let mut p = POINT { x: 0, y: 0 };
    GetCursorPos(&mut p);
    show(if vert() { p.y } else { p.x });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_is_there_only_when_there_is_something_to_do() {
        for s in [Status::Updating("v0.8.49".into()), Status::Restart(vec!["Taskbar"]), Status::Available("v0.8.49".into())] {
            assert!(waits(&s), "{s:?}");
        }
        assert!(!waits(&Status::Current) && !waits(&Status::Unknown));
        let t = tip("v0.8.48", &Status::Restart(vec!["Taskbar", "Winypad"]));
        assert!(t.contains("v0.8.48") && t.contains("Taskbar, Winypad") && t.lines().count() == 3, "{t}");
    }
}
