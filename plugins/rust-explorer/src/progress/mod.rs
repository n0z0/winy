#![allow(unsafe_op_in_unsafe_fn)]
//! A Windows 11 style file-operation dialog for background jobs (copy, move, delete, packing, unpacking), one for each job. It
//! reads its job on a timer, shows the percentage, progress bar, speed, remaining time and current file, and has
//! Pause / Resume and Cancel buttons. It sits in the taskbar like any top-level window and closes itself shortly after the job
//! completes. It comes when a job takes longer than a moment, above the other windows and without the keyboard: the person goes on
//! with the files meanwhile. Only a caller that waits for the end (`at_once`) gets it at once, with the keyboard.
use super::*;
mod panel;
use panel::{Action, Panel};
mod paint;
use paint::{draw_button, hit, paint};
mod place;
use crate::jobs::Progress;
use std::{cell::RefCell, ptr, mem::zeroed, sync::{Arc, atomic::Ordering}, time::{Duration, Instant}};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::{
    Foundation::{HWND, LRESULT, RECT},
    Graphics::Gdi::{GetSysColorBrush, InvalidateRect},
    UI::{Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent}, WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow,
        MSG, PeekMessageW, PM_REMOVE, PostQuitMessage, TranslateMessage, DispatchMessageW, WM_KEYDOWN, WM_QUIT,
        IsWindow, IsWindowVisible, KillTimer, LoadCursorW, LoadIconW, PostMessageW, RegisterClassW, SetTimer, ShowWindow,
        FLASHWINFO, FLASHW_TIMERNOFG, FLASHW_TRAY, FlashWindowEx, GetWindowRect,
        SetForegroundWindow, SetWindowPos, SystemParametersInfoW, WNDCLASSW, SW_SHOW, SW_SHOWNOACTIVATE, WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_QUERYENDSESSION,
        WM_PAINT, WM_TIMER, WM_LBUTTONDOWN, WM_MOUSEMOVE, WS_CAPTION, WS_EX_APPWINDOW,
        WS_OVERLAPPED, WS_SYSMENU, IDC_ARROW, SPI_GETWORKAREA, HWND_TOPMOST, HWND_NOTOPMOST,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOACTIVATE,
    }},
};

const CLASS: &str = "RxProgress";
const TIMER: usize = 1;
const LINGER_MS: u64 = 250; // the completed state stays this long before the window closes itself
const SHOW_AFTER_MS: u128 = 400; // a job that is over sooner needs no window
const WM_MOUSELEAVE: u32 = 0x02A3; // not exported under the enabled features
const WM_JOB_ENDED: u32 = 0x8000 + 0x51; // posted by a job's worker when it finishes, so the dialog does not wait for its timer

#[derive(Clone, Default)]
struct Snap {
    what: String,
    current: String,
    files: u64,
    total_files: u64,
    bytes: u64,
    total_bytes: u64,
    pct: u32,
    done: bool,
    failed: bool,
    cancelled: bool,
    paused: bool,
    held: Option<String>, // waits for this job
    speed: u64,
    eta: Option<u64>,
    panel: Option<Panel>,
}

/// One window and its job.
struct View {
    hw: HWND,
    job: Arc<Progress>,
    snap: Snap,
    hover: Action,
    tracking: bool,
    since: Instant,
    done_at: Option<Instant>, // when the job finished and the countdown to close began
}

thread_local! { static VIEWS: RefCell<Vec<View>> = const { RefCell::new(Vec::new()) }; }

/// `f` must not call Windows: a message to the window would ask for its view again.
fn view<R>(hw: HWND, f: impl FnOnce(&mut View) -> R) -> Option<R> {
    VIEWS.with_borrow_mut(|v| v.iter_mut().find(|v| v.hw == hw).map(f))
}

fn job(hw: HWND) -> Option<Arc<Progress>> { view(hw, |v| v.job.clone()) }

/// Above the other windows, without always staying there. A plain SetForegroundWindow from a background process can be refused by
/// the foreground lock (the dialog would open at the bottom of the stack), so it briefly goes topmost and back.
unsafe fn bring_to_front(h: HWND, keyboard: bool) {
    SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    SetWindowPos(h, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | if keyboard { 0 } else { SWP_NOACTIVATE });
    if keyboard { SetForegroundWindow(h); }
}

/// The dialog of a new job. False: Windows gave no window.
pub(super) unsafe fn show(job: &Arc<Progress>, at_once: bool) -> bool {
    let inst = GetModuleHandleW(ptr::null());
    let cls = w(CLASS);
    RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: cls.as_ptr(),
        hCursor: LoadCursorW(0 as _, IDC_ARROW), hIcon: LoadIconW(inst, 1 as _),
        hbrBackground: GetSysColorBrush(1) as _, ..std::mem::zeroed()
    });
    let (ww, wh) = (ui::sc(500), ui::sc(236));
    let mut area: RECT = zeroed();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area as *mut _ as _, 0);
    let taken: Vec<RECT> = windows().into_iter().map(|h| { let mut r: RECT = zeroed(); GetWindowRect(h, &mut r); r }).collect();
    let (x, y) = place::free(&area, (ww, wh), &taken, ui::sc(12));
    // WS_EX_APPWINDOW (not a tool window): the dialog gets its own taskbar button while the operation runs
    let hw = CreateWindowExW(WS_EX_APPWINDOW, cls.as_ptr(), w(&job.what).as_ptr(),
        WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU, x, y, ww, wh, 0 as _, 0 as _, inst, ptr::null());
    if hw.is_null() { return false; }
    let snap = Snap { what: job.what.clone(), ..Snap::default() };
    VIEWS.with_borrow_mut(|v| v.push(View { hw, job: job.clone(), snap, hover: Action::None, tracking: false, since: Instant::now(), done_at: None }));
    job.window.store(hw as isize, Ordering::Relaxed);
    ui::dark_title(hw);
    if SetTimer(hw, TIMER, 120, None) == 0 { DestroyWindow(hw); return false; }
    if at_once {
        ShowWindow(hw, SW_SHOW);
        bring_to_front(hw, true);
    }
    true
}

fn windows() -> Vec<HWND> { VIEWS.with_borrow(|v| v.iter().map(|v| v.hw).collect()) }

/// One round of the dialogs alone, for a thread that waits for a job: they can be paused, cancelled and answered as before, and no
/// other operation starts meanwhile. Returns the exit code when the program is to end.
unsafe fn serve() -> Option<i32> {
    let (mut msg, mut any) = (MSG::default(), false);
    for hw in windows() {
        while PeekMessageW(&mut msg, hw, 0, 0, PM_REMOVE) != 0 {
            if msg.message == WM_QUIT { return Some(msg.wParam as i32); }
            any = true;
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    if !any { std::thread::sleep(Duration::from_millis(10)); }
    None
}

/// OLE Drop and Undo need an answer before returning to their caller.
pub(super) fn wait_for_result(job: &Progress, finished: impl Fn() -> bool) {
    unsafe {
        while !finished() && IsWindow(job.window.load(Ordering::Relaxed) as HWND) != 0 {
            if let Some(code) = serve() {
                job.stop();
                return PostQuitMessage(code);
            }
        }
    }
}

/// The last window of files has closed: what still runs goes on, with its own windows.
pub(super) fn wait_for_all() {
    while jobs::busy() { unsafe { serve(); } }
}

/// Called from a job's worker thread when the job is over: wakes the dialog at once instead of letting it notice on its
/// next 120 ms timer tick.
pub(super) unsafe fn job_ended(job: &Progress) {
    let h = job.window.load(Ordering::Relaxed) as HWND;
    if !h.is_null() {
        PostMessageW(h, WM_JOB_ENDED, 0, 0);
    }
}

/// Called from a job's worker thread when the shell goes on with the job and shows that in a window of its own.
pub(super) unsafe fn hand_over(job: &Progress) {
    let h = job.window.swap(0, Ordering::Relaxed) as HWND;
    if !h.is_null() { PostMessageW(h, WM_JOB_ENDED, 1, 0); }
}

/// Refresh the snapshot from the job; when it is over, latch the completed state (once); the caller then
/// closes the window after a short pause.
unsafe fn tick(hw: HWND) -> bool {
    let Some((job, previous)) = view(hw, |v| (v.job.clone(), v.snap.panel.take())) else { return false };
    let had = previous.is_some();
    if let Some(end) = job.end() {
        if had { panel::resize(hw, false); }
        return view(hw, |v| {
            if v.snap.done { return false; }
            // the job's real final counts: the dialog may never have polled it while it ran
            let s = &end.last;
            v.snap = Snap {
                what: s.what.clone(), files: s.files, total_files: s.total_files, bytes: s.bytes, total_bytes: s.total_bytes,
                pct: if end.cancelled || end.failed { s.pct } else { 100 }, // keep the partial percentage on failure
                done: true, cancelled: end.cancelled, failed: end.failed && !end.cancelled, ..Snap::default()
            };
            true
        }).unwrap_or(false);
    }
    let s = job.snapshot();
    let expanded = s.notice.is_some();
    let panel_changed = previous.as_ref().map(|p| &p.notice) != s.notice.as_ref();
    let asks = panel_changed && expanded && !had;
    let mut panel = if panel_changed { s.notice.map(Panel::new) } else { previous };
    let checked = panel.as_mut().is_some_and(Panel::poll_close);
    let changed = view(hw, |v| {
        let o = &v.snap;
        let changed = o.pct != s.pct || o.files != s.files || o.bytes != s.bytes || o.paused != s.paused || o.held != s.held
            || o.eta != s.eta || o.speed != s.speed || o.current != s.current;
        v.snap = Snap {
            what: s.what, current: s.current, files: s.files, total_files: s.total_files, bytes: s.bytes, total_bytes: s.total_bytes,
            pct: s.pct, paused: s.paused, held: s.held, speed: s.speed, eta: s.eta, panel, ..Snap::default()
        };
        if panel_changed { v.hover = Action::None; }
        changed
    }).unwrap_or(false);
    if expanded != had { panel::resize(hw, expanded); }
    if asks { ask(hw); }
    changed || panel_changed || checked
}

/// The job cannot go on without an answer: its window comes up, and its button in the bar blinks until it is looked at.
unsafe fn ask(hw: HWND) {
    if IsWindowVisible(hw) == 0 { ShowWindow(hw, SW_SHOWNOACTIVATE); }
    bring_to_front(hw, false);
    FlashWindowEx(&FLASHWINFO { cbSize: size_of::<FLASHWINFO>() as u32, hwnd: hw, dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG, uCount: 0, dwTimeout: 0 });
}

/// Refreshes the dialog from the job: repaints when anything changed, and once the job is over closes the window when
/// the short completed state has been shown (a one-shot timer wakes it at that moment instead of polling).
unsafe fn refresh(hw: HWND) {
    if tick(hw) {
        InvalidateRect(hw, ptr::null(), 0);
    }
    let Some((done, since, late)) = view(hw, |v| {
        if v.snap.done && v.done_at.is_none() { v.done_at = Some(Instant::now()); }
        (v.snap.done, v.done_at, v.since.elapsed().as_millis() >= SHOW_AFTER_MS)
    }) else { return };
    let seen = IsWindowVisible(hw) != 0;
    if !done {
        if !seen && late {
            ShowWindow(hw, SW_SHOWNOACTIVATE);
            bring_to_front(hw, false);
        }
        return;
    }
    let (linger, elapsed) = (Duration::from_millis(LINGER_MS), since.map_or(Duration::ZERO, |t| t.elapsed()));
    if elapsed >= linger || !seen {
        DestroyWindow(hw);
    } else {
        SetTimer(hw, TIMER, (linger - elapsed).as_millis().max(1) as u32, None);
    }
}

unsafe extern "system" fn proc(hw: HWND, msg: u32, wp: usize, lp: isize) -> LRESULT {
    let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
    match msg {
        WM_PAINT => { paint(hw); 0 },
        WM_ERASEBKGND => 1,
        WM_JOB_ENDED if wp == 1 => { DestroyWindow(hw); 0 } // not WM_CLOSE, which stops the job
        WM_TIMER | WM_JOB_ENDED => { refresh(hw); 0 },
        WM_MOUSEMOVE => {
            let hit = hit(hw, x, y);
            let Some((moved, tracking)) = view(hw, |v| (std::mem::replace(&mut v.hover, hit) != hit, std::mem::replace(&mut v.tracking, true))) else { return 0 };
            if moved { InvalidateRect(hw, ptr::null(), 0); }
            if !tracking {
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hw, dwHoverTime: 0 });
            }
            0
        }
        WM_MOUSELEAVE => {
            let was = view(hw, |v| { v.tracking = false; std::mem::replace(&mut v.hover, Action::None) });
            if was.is_some_and(|a| a != Action::None) { InvalidateRect(hw, ptr::null(), 0); }
            0
        }
        WM_LBUTTONDOWN => {
            let Some(job) = job(hw) else { return 0 };
            match hit(hw, x, y) {
                Action::None => return 0,
                Action::Cancel if view(hw, |v| v.snap.done) == Some(true) => { DestroyWindow(hw); return 0; }
                Action::Cancel => job.stop(),
                Action::Pause => job.toggle_pause(),
                action => if let Some(mut panel) = view(hw, |v| v.snap.panel.clone()).flatten() {
                    panel.click(action);
                    view(hw, |v| v.snap.panel = Some(panel));
                },
            }
            view(hw, |v| v.hover = Action::None);
            tick(hw);
            InvalidateRect(hw, ptr::null(), 0);
            0
        }
        WM_KEYDOWN if wp == 0x1b => {
            if view(hw, |v| v.snap.panel.as_mut().is_some_and(Panel::back)) == Some(false) {
                if let Some(job) = job(hw) { job.stop(); }
            }
            InvalidateRect(hw, ptr::null(), 0);
            0
        }
        WM_QUERYENDSESSION => !jobs::busy() as LRESULT,
        WM_CLOSE => {
            if let Some(job) = job(hw) { job.stop(); } // nothing to stop when it is over
            DestroyWindow(hw);
            0
        }
        WM_DESTROY => {
            KillTimer(hw, TIMER);
            if let Some(job) = job(hw) { job.window.store(0, Ordering::Relaxed); }
            VIEWS.with_borrow_mut(|v| v.retain(|v| v.hw != hw));
            0
        }
        _ => DefWindowProcW(hw, msg, wp, lp),
    }
}
