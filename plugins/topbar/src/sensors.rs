//! The dot in the tray while a program uses the camera (green) or the microphone (orange), and a notice when a program does so
//! for the first time. Microsoft's own programs are told like any other. A thread sleeps until Windows changes its record
//! (`common::sensors`): no polling, and neither device is opened here.
use super::*;
use std::sync::Mutex;
use winy_common::{notices::{self, Notice}, sensors::{self, Kind, Use}};

/// The dot always stays on the bar: behind the chevron it would warn nobody.
pub(crate) const KEY: &str = "winy-sensors";
const UID: u32 = 0x5e05;

static LIVE: Mutex<Vec<Use>> = Mutex::new(Vec::new());
static FIRST: Mutex<Vec<Use>> = Mutex::new(Vec::new());

/// Waits for changes for as long as the bar runs.
pub(crate) fn start(bar: HWND) {
    let bar = bar as usize;
    shared::spawn(move || unsafe { watch(bar as HWND) });
}

/// For the list: with who signed the program, which takes a moment, so not on the bar's own thread.
fn noticed(u: &Use) -> Notice {
    let by = if u.path.is_empty() { String::new() } else { winy_common::signature::check(&u.path).code() };
    Notice { by, ..Notice::new(if u.kind == Kind::Camera { notices::Kind::Camera } else { notices::Kind::Mic }, &u.name, &u.path) }
}

unsafe fn watch(bar: HWND) {
    use windows_sys::Win32::System::{Registry::*, Threading::{CreateEventW, INFINITE, WaitForMultipleObjects}};
    // (key, event) of each half of the record that can be opened
    let mut on: Vec<(HKEY, HANDLE)> = vec![];
    for path in sensors::keys() {
        let (root, sub) = path.split_once('\\').unwrap_or_default();
        let root = if root == "HKCU" { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE };
        let mut k = null_mut();
        if RegOpenKeyExW(root, wide(sub).as_ptr(), 0, KEY_NOTIFY, &mut k) == 0 {
            on.push((k, CreateEventW(null(), 0, 0, null())));
        }
    }
    let events: Vec<HANDLE> = on.iter().map(|x| x.1).collect();
    loop {
        // armed before reading, so that nothing is missed in between
        let armed = on.iter().all(|&(k, e)| RegNotifyChangeKeyValue(k, 1, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, e, 1) == 0);
        let now: Vec<Use> = [Kind::Camera, Kind::Mic].into_iter().flat_map(sensors::uses).collect();
        let first = sensors::first_uses(&now);
        notices::add(&first.iter().map(noticed).collect::<Vec<_>>()); // kept, whether it can be shown now or not
        FIRST.lock().unwrap().extend(first);
        *LIVE.lock().unwrap() = now.into_iter().filter(|u| u.live).collect();
        PostMessageW(bar, SENSORS, 0, 0);
        if events.is_empty() || !armed {
            return;
        }
        WaitForMultipleObjects(events.len() as u32, events.as_ptr(), 0, INFINITE);
        std::thread::sleep(std::time::Duration::from_millis(250)); // Windows writes several values for one use
    }
}

fn device(k: Kind) -> &'static str {
    match k {
        Kind::Camera => t!("Камера", "Camera", ja: "カメラ", pt: "Câmera", zh: "摄像头", es: "Cámara", de: "Kamera", fr: "Caméra", tr: "Kamera", tw: "攝影機", ko: "카메라", uk: "Камера", id: "Kamera"),
        _ => t!("Микрофон", "Microphone", ja: "マイク", pt: "Microfone", zh: "麦克风", es: "Micrófono", de: "Mikrofon", fr: "Microphone", tr: "Mikrofon", tw: "麥克風", ko: "마이크", uk: "Мікрофон", id: "Mikrofon"),
    }
}

fn lines(v: &[Use]) -> String {
    v.iter().map(|u| format!("{}: {}", device(u.kind), u.name)).collect::<Vec<_>>().join("\n")
}

/// A 32x32 icon: its own pixels (bottom up, BGRA) and an empty mask. `at` tells the colour and how much of it is there, from the
/// middle of the icon.
pub(crate) unsafe fn icon_of(at: impl Fn(f32, f32) -> ([u8; 3], f32)) -> HICON {
    const N: i32 = 32;
    let mut d: Vec<u8> = vec![];
    for v in [40, N, N * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        d.extend(v.to_le_bytes());
    }
    for y in 0..N {
        for x in 0..N {
            let ([r, g, b], full) = at(x as f32 - 15.5, 15.5 - y as f32);
            d.extend([b, g, r, (full * 255.0) as u8]);
        }
    }
    d.resize(d.len() + (N * N / 8) as usize, 0);
    CreateIconFromResourceEx(d.as_ptr(), d.len() as u32, 1, 0x0003_0000, N, N, 0)
}

unsafe fn dot(colour: [u8; 3]) -> HICON {
    icon_of(|x, y| (colour, (10.5 - (x * x + y * y).sqrt()).clamp(0.0, 1.0)))
}

/// SENSORS: the record changed.
pub(crate) unsafe fn changed(bar: HWND) {
    let live = LIVE.lock().unwrap().clone();
    TAPPS.with_borrow_mut(|t| {
        if let Some(i) = t.iter().position(|x| x.key == KEY) {
            DestroyIcon(t.remove(i).icon);
        }
        if !live.is_empty() {
            let camera = live.iter().any(|u| u.kind == Kind::Camera);
            let icon = dot(if camera { [48, 200, 88] } else { [255, 149, 0] });
            let pid = std::process::id();
            t.push(TIcon { hwnd: bar, uid: UID, guid: [0; 16], pid, icon, cb: SENSOR_CLICK, ver: 0, hidden: false, standard_tip: false, tip: lines(&live), key: KEY.into(), overflow_key: KEY.into() });
        }
    });
    noticed::sync(bar);
    notice(bar);
}

/// Nothing waits any more: it was read on the page.
pub(crate) fn seen() {
    FIRST.lock().unwrap().clear();
}

/// Told now, or with the next change when nothing may pop up.
unsafe fn notice(bar: HWND) {
    if !sensors::warn_on() {
        FIRST.lock().unwrap().clear();
        return;
    }
    let first = FIRST.lock().unwrap().clone();
    if first.is_empty() {
        return;
    }
    let head = t!("Первое использование", "Used for the first time", ja: "初めて使用されました", pt: "Usado pela primeira vez", zh: "首次使用", es: "Usado por primera vez", de: "Zum ersten Mal benutzt", fr: "Première utilisation", tr: "İlk kez kullanıldı", tw: "首次使用", ko: "처음 사용됨", uk: "Перше використання", id: "Dipakai untuk pertama kali");
    if noticed::tell(bar, format!("{head}\n{}", lines(&first))) {
        FIRST.lock().unwrap().retain(|u| !first.contains(u));
    }
}

unsafe fn tell(bar: HWND, text: String) -> bool {
    KillTimer(bar, 2);
    let shown = show_tip(text, tip_cx(&bar_layout(bar), CLOCK), false);
    if shown {
        SetTimer(bar, 6, 12_000, None); // timer 6 hides the tip
    }
    shown
}

/// SENSOR_CLICK: who is using the devices now.
pub(crate) unsafe fn clicked(bar: HWND, ev: u32) {
    let live = LIVE.lock().unwrap().clone();
    if matches!(ev, WM_LBUTTONUP | WM_RBUTTONUP) && !live.is_empty() {
        tell(bar, lines(&live));
    }
}
