//! "Safely remove hardware" on the bar (`common::removable`): the list in the bar's menu, and a mark in the tray for as long as a USB
//! disk or a card is there. A click on the mark opens the list, a click on a disk takes it out, and the bar says how it went.
use super::*;
use std::sync::{Mutex, atomic::AtomicU32};
use winy_common::removable::{self, Disk};

pub(crate) const KEY: &str = "winy-eject";
const UID: u32 = 0x5e08;
const SHOWN_MS: u32 = 12_000;
/// What EJECTED says with `lp`, besides the mouse's messages: there is something to tell, the disks were looked at.
const TELL: isize = 0;
const LOOKED: isize = 1;

static SAID: Mutex<Option<String>> = Mutex::new(None);
static THERE: Mutex<Vec<Disk>> = Mutex::new(Vec::new());
static TURN: AtomicU32 = AtomicU32::new(0);

/// White on violet: a plug, its two pins up.
unsafe fn icon() -> HICON {
    sensors::icon_of(|x, y| {
        let pins = (1.4..=3.8).contains(&x.abs()) && (-7.5..=-2.0).contains(&y);
        let body = x.abs() <= 5.6 && (-2.0..=2.6).contains(&y);
        let cable = x.abs() <= 1.3 && (2.6..=7.8).contains(&y);
        (if pins || body || cable { [255, 255, 255] } else { [112, 72, 200] }, (12.0 - (x * x + y * y).sqrt()).clamp(0.0, 1.0))
    })
}

/// Looks which disks there are, on a thread and once for the several messages that Windows sends for one stick.
pub(crate) fn look(bar: HWND, wait_ms: u64) {
    let (bar, turn) = (bar as isize, TURN.fetch_add(1, Relaxed) + 1);
    crate::shared::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(wait_ms));
        if TURN.load(Relaxed) == turn {
            let now = removable::disks();
            *THERE.lock().unwrap() = now;
            unsafe { PostMessageW(bar as HWND, EJECTED, 0, LOOKED) };
        }
    });
}

/// Puts the mark up or takes it away.
unsafe fn sync(bar: HWND) {
    let there: Vec<String> = THERE.lock().unwrap().iter().map(Disk::label).collect();
    TAPPS.with_borrow_mut(|t| {
        if let Some(i) = t.iter().position(|x| x.key == KEY) {
            DestroyIcon(t.remove(i).icon);
        }
        if !there.is_empty() {
            let (pid, tip) = (std::process::id(), format!("{}\n{}", removable::title(), there.join("\n")));
            t.push(TIcon { hwnd: bar, uid: UID, guid: [0; 16], pid, icon: icon(), cb: EJECTED, ver: 0, hidden: false, standard_tip: false, tip, key: KEY.into(), overflow_key: KEY.into() });
        }
    });
    repaint_if_changed(bar, false);
}

unsafe fn tell(bar: HWND, text: String) {
    KillTimer(bar, 2);
    if show_tip(text, tip_cx(&bar_layout(bar), CLOCK), false) {
        SetTimer(bar, 6, SHOWN_MS, None); // timer 6 hides the tip
    }
}

/// The list at `x` along the bar.
pub(crate) unsafe fn show(x: i32) {
    let list = removable::disks();
    let rows = if list.is_empty() { vec![fly::MItem::head(removable::nothing())] } else { list.iter().map(|d| fly::MItem::new(d.label())).collect() };
    fly::menu(x, Some((null_mut(), "\u{E88E}", removable::title().into(), String::new())), rows, move |i| {
        let Some(d) = list.into_iter().nth(i) else { return };
        unsafe { tell(BAR.load(Relaxed) as HWND, removable::working().into()) };
        crate::shared::spawn(move || {
            *SAID.lock().unwrap() = Some(d.take_out().1);
            unsafe { PostMessageW(BAR.load(Relaxed) as HWND, EJECTED, 0, TELL) };
        });
    });
}

/// EJECTED: `lp` is TELL, LOOKED or the mouse's message on the mark.
pub(crate) unsafe fn on_message(bar: HWND, lp: LPARAM) {
    match lp {
        TELL => {
            if let Some(text) = SAID.lock().unwrap().take() {
                tell(bar, text);
            }
            look(bar, 0);
        }
        LOOKED => sync(bar),
        _ if matches!(lp as u32, WM_LBUTTONUP | WM_RBUTTONUP) => {
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            hide_tip(bar);
            show(if vert() { p.y } else { p.x });
        }
        _ => {}
    }
}
