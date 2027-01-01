//! What Winy noticed (`common::notices`) on the bar: a notice that a click opens, and a mark in the tray for as long as nobody has
//! looked at it. The list itself is a page of Winy Settings, Security.
use super::*;
use winy_common::notices::{self, Notice};

/// The mark stays on the bar, not behind the chevron.
pub(crate) const KEY: &str = "winy-noticed";
const UID: u32 = 0x5e06;
const SHOWN_MS: u32 = 12_000;
/// What could not be told is tried again: soon while another notice is on screen, else when "do not disturb" may have ended.
pub(crate) const AGAIN_TIMER: usize = 53;
const SOON_MS: u32 = SHOWN_MS + 3_000;
const QUIET_MS: u32 = 5 * 60_000;

thread_local! {
    /// The notice on screen opens the page.
    static LINK: Cell<bool> = const { Cell::new(false) };
    /// A notice of `tell` is on screen, whether a click opens the page or there is none.
    static OURS: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn is_link() -> bool {
    LINK.get()
}

pub(crate) fn unlink() {
    LINK.set(false);
    OURS.set(false);
}

pub(crate) fn asked_for() -> bool {
    winy_common::autoruns::warn_on() || winy_common::sensors::warn_on()
}

/// Asks the watchers again after a while whether they have something to tell. The timer runs only while something waits.
pub(crate) unsafe fn later(bar: HWND) {
    SetTimer(bar, AGAIN_TIMER, if quiet::on() { QUIET_MS } else { SOON_MS }, None);
}

pub(crate) unsafe fn again(bar: HWND) {
    KillTimer(bar, AGAIN_TIMER);
    for watcher in [AUTORUNS, EXCLUSIONS, SENSORS] {
        PostMessageW(bar, watcher, 0, 0); // each says nothing when nothing waits
    }
}

/// Shows `text` above the clock. False when nothing may be shown now: "do not disturb", a program in full screen, or another
/// notice that nobody has had the time to read. It is asked again later.
pub(crate) unsafe fn tell(bar: HWND, text: String) -> bool {
    let busy = OURS.get() && IsWindowVisible(TIPWND.get()) != 0;
    let shown = !busy && !quiet::on() && show(bar, text);
    if !shown {
        later(bar);
    }
    shown
}

unsafe fn show(bar: HWND, text: String) -> bool {
    let more = winy_common::settings::has_notices_page();
    let click = t!("Нажмите, чтобы увидеть подробности", "Click for details", ja: "クリックして詳細を表示", pt: "Clique para ver os detalhes", zh: "点击查看详情", es: "Haz clic para ver los detalles", de: "Für Details klicken", fr: "Cliquez pour voir les détails", tr: "Ayrıntılar için tıklayın", tw: "按一下以查看詳細資料", ko: "자세히 보려면 클릭하세요", uk: "Натисніть, щоб побачити подробиці", id: "Klik untuk detailnya");
    KillTimer(bar, 2);
    let shown = show_tip(if more { format!("{text}\n\n{click}") } else { text }, tip_cx(&bar_layout(bar), CLOCK), false);
    if shown {
        LINK.set(more);
        OURS.set(true);
        SetTimer(bar, 6, SHOWN_MS, None); // timer 6 hides the tip, not while the pointer is on it
    }
    shown
}

/// The page with all of them; the mark goes, also when Settings is not installed.
pub(crate) unsafe fn open(bar: HWND) {
    unlink();
    hide_tip(bar);
    if !winy_common::settings::open_notices() {
        notices::mark_read();
    }
}

/// NOTICED: a click on the mark (`lp` is the mouse message).
pub(crate) unsafe fn clicked(bar: HWND, ev: u32) {
    if matches!(ev, WM_LBUTTONUP | WM_RBUTTONUP) {
        open(bar);
    }
}

fn tip(new: &[Notice]) -> String {
    let n = new.len();
    let head = tf!("Winy: новое, что стоит посмотреть ({n})", "Winy noticed something new ({n})", ja: "Winy が新しい動作を検出しました ({n})", pt: "O Winy notou algo novo ({n})", zh: "Winy 发现了新情况 ({n})", es: "Winy notó algo nuevo ({n})", de: "Winy hat etwas Neues bemerkt ({n})", fr: "Winy a remarqué du nouveau ({n})", tr: "Winy yeni bir şey fark etti ({n})", tw: "Winy 發現了新情況 ({n})", ko: "Winy가 새로운 동작을 발견했습니다 ({n})", uk: "Winy помітила нове ({n})", id: "Winy melihat sesuatu yang baru ({n})");
    let mut lines = vec![head];
    lines.extend(new.iter().take(4).map(|x| format!("{}  {}", x.when.get(11..).unwrap_or(""), if x.kind == notices::Kind::Exclusion { &x.name } else { x.name.rsplit('\\').next().unwrap_or(&x.name) })));
    lines.join("\n")
}

/// Blue, with an exclamation mark: the camera's and the microphone's dots are green and orange.
unsafe fn icon() -> HICON {
    sensors::icon_of(|x, y| {
        let far = (x * x + y * y).sqrt();
        let mark = (x.abs() <= 1.6 && (-6.5..=1.8).contains(&y)) || x * x + (y - 5.4) * (y - 5.4) <= 3.6;
        (if mark { [255, 255, 255] } else { [38, 122, 240] }, (12.0 - far).clamp(0.0, 1.0))
    })
}

/// The list was read or emptied: what waits to be told was on that page. Without the page nobody has read it, so it is still told.
pub(crate) fn read() {
    if winy_common::settings::has_notices_page() && notices::unread().is_empty() {
        autoruns::seen();
        exclusions::seen();
        sensors::seen();
    }
}

/// Puts the mark up or takes it away.
pub(crate) unsafe fn sync(bar: HWND) {
    let new = if asked_for() { notices::unread() } else { vec![] };
    TAPPS.with_borrow_mut(|t| {
        if let Some(i) = t.iter().position(|x| x.key == KEY) {
            DestroyIcon(t.remove(i).icon);
        }
        if !new.is_empty() {
            let pid = std::process::id();
            t.push(TIcon { hwnd: bar, uid: UID, guid: [0; 16], pid, icon: icon(), cb: NOTICED, ver: 0, hidden: false, standard_tip: false, tip: tip(&new), key: KEY.into(), overflow_key: KEY.into() });
        }
    });
    repaint_if_changed(bar, false);
}
