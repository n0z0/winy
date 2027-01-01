//! What the window does while the shell's menu is built and shown by a thread of its own.
use std::sync::atomic::{AtomicIsize, AtomicU8, Ordering::*};
use windows_sys::Win32::{Foundation::{HANDLE, POINT}, Graphics::Gdi::ClientToScreen, UI::WindowsAndMessaging::*};

const BUILDING: u8 = 0;
const SHOWN: u8 = 1;
const GIVEN_UP: u8 = 2;

/// The thread that builds the menu and the window that waits for it. Only one of them can be first: a menu that opened after the window
/// had given it up would have rows that do nothing.
#[derive(Default)]
pub(super) struct Wanted {
    state: AtomicU8,
    host: AtomicIsize,
}

impl Wanted {
    /// The menu is ready. False: nobody waits for it any more, and it must not open.
    pub(super) fn show(&self, host: isize) -> bool {
        self.host.store(host, Relaxed);
        self.state.compare_exchange(BUILDING, SHOWN, AcqRel, Acquire).is_ok()
    }

    /// False: too late, the menu opens.
    fn give_up(&self) -> bool {
        self.state.compare_exchange(BUILDING, GIVEN_UP, AcqRel, Acquire).is_ok()
    }

    pub(super) fn given_up(&self) -> bool {
        self.state.load(Acquire) == GIVEN_UP
    }

    /// The menu's own thread never hears of a click beside it.
    fn end(&self) {
        unsafe { PostMessageW(self.host.load(Relaxed) as _, WM_CANCELMODE, 0, 0) };
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Waited {
    /// The menu was there, and the answer is too.
    Answered,
    /// Escape, or a click somewhere else, before there was a menu.
    NotWanted,
    /// Something that adds rows to the menu holds it up.
    TooSlow,
}

/// Whether the window in front is one of this program. None: Windows is between two, and nobody has it.
fn in_front() -> Option<bool> {
    unsafe {
        let (h, mut pid) = (GetForegroundWindow(), 0);
        GetWindowThreadProcessId(h, &mut pid);
        (!h.is_null()).then_some(pid == std::process::id())
    }
}

/// Where a click was, on the screen. Not `pt`: that is 0, 0 in a click that a program has posted (measured).
fn place(click: &MSG) -> (i32, i32) {
    let mut p = POINT { x: click.lParam as i16 as i32, y: (click.lParam >> 16) as i16 as i32 };
    unsafe { ClientToScreen(click.hwnd, &mut p) };
    (p.x, p.y)
}

/// `at`: where the click was, on the screen.
pub(super) fn wait_menu_event(done_ev: HANDLE, menu: &Wanted, at: (i32, i32), timeout_ms: u64) -> Waited {
    wait_while(done_ev, menu, at, timeout_ms, in_front)
}

fn wait_while(done_ev: HANDLE, menu: &Wanted, at: (i32, i32), timeout_ms: u64, in_front: impl Fn() -> Option<bool>) -> Waited {
    // the person went on in another program: a menu or a message of this one must not come over it. Only if this one was in front before
    let here = in_front() == Some(true);
    let started = std::time::Instant::now();
    let near = crate::ui::sc(8);
    let mut again = false; // the button of a repeated click is still down
    let mut behind: Option<std::time::Instant> = None; // since when another program has been in front of the open menu
    loop {
        let shown = menu.state.load(Acquire) == SHOWN;
        // Another program came to the front while the menu was built. Windows closes a menu only when its own window was in front, and
        // this one could not get there: it would stay over the other program, deaf to Escape, and hold up this window.
        if !shown || in_front() != Some(false) {
            behind = None;
        } else if behind.get_or_insert_with(std::time::Instant::now).elapsed().as_millis() >= 150 {
            menu.end();
            behind = None;
        }
        let wait_ms = if shown {
            100u32
        } else {
            let elapsed = started.elapsed().as_millis() as u64;
            if elapsed >= timeout_ms && menu.give_up() {
                return if here && in_front() == Some(false) { Waited::NotWanted } else { Waited::TooSlow };
            }
            timeout_ms.saturating_sub(elapsed).min(50) as u32
        };
        let r = unsafe { MsgWaitForMultipleObjects(1, &done_ev, 0, wait_ms, QS_PAINT | QS_TIMER | QS_SENDMESSAGE | QS_KEY | QS_MOUSE) };
        if r == 0 { return Waited::Answered; } // WAIT_OBJECT_0: worker finished
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            let mut next = |m: u32, how: u32| (PeekMessageW(&mut msg, std::ptr::null_mut(), m, m, how) != 0).then_some(msg);
            // Keep the main window painting and responsive to DWM/SendMessage while QueryContextMenu runs off-thread.
            while let Some(m) = next(WM_PAINT, PM_REMOVE) { DispatchMessageW(&m); }
            while let Some(m) = next(WM_TIMER, PM_REMOVE) { DispatchMessageW(&m); }
            while let Some(m) = next(WM_KEYDOWN, PM_REMOVE) {
                // also when it is shown: the key came here, so the menu does not have the keyboard
                if m.wParam == 0x1B {
                    if !shown && menu.give_up() { return Waited::NotWanted; }
                    menu.end();
                }
            }
            // The pointer passes over the window while the menu is open. Moves that nobody reads for 5 seconds make Windows take the
            // window for hung and lay one of its own over it, with the old white title bar.
            for m in [WM_MOUSEMOVE, WM_NCMOUSEMOVE, WM_MOUSEWHEEL, WM_MOUSEHWHEEL] {
                while next(m, PM_REMOVE).is_some() {}
            }
            // Nothing came yet and somebody clicks once more on the same place: the menu is on its way. Left in the queue, the click would
            // end the menu as soon as it opens.
            if !shown {
                for m in [WM_RBUTTONDOWN, WM_RBUTTONDBLCLK] {
                    while next(m, PM_NOREMOVE).is_some_and(|c| { let (x, y) = place(&c); (x - at.0).abs() <= near && (y - at.1).abs() <= near }) {
                        next(m, PM_REMOVE);
                        again = true;
                    }
                }
            }
            // without its press, the release of the button would open a second menu after this one
            if again {
                while let Some(up) = next(WM_RBUTTONUP, PM_NOREMOVE) {
                    if next(WM_RBUTTONDOWN, PM_NOREMOVE).is_some_and(|down| down.time < up.time) { break; } // the release of a later click
                    next(WM_RBUTTONUP, PM_REMOVE);
                    again = false;
                }
            }
            // Any other click ends the menu, or the wait for it, and then does what it does without a menu.
            if [WM_LBUTTONDOWN, WM_RBUTTONDOWN, WM_RBUTTONDBLCLK, WM_MBUTTONDOWN, WM_NCLBUTTONDOWN, WM_NCRBUTTONDOWN].iter().any(|&m| next(m, PM_NOREMOVE).is_some()) {
                if !shown && menu.give_up() { return Waited::NotWanted; }
                menu.end();
            }
            let _ = PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::{Arc, Barrier}, time::{Duration, Instant}};
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::{CreateEventW, SetEvent}};

    fn event() -> HANDLE { unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) } }

    #[test]
    fn a_menu_that_was_given_up_does_not_open() {
        let ev = event();
        let menu = Wanted::default();
        assert_eq!(wait_while(ev, &menu, (0, 0), 60, || None), Waited::TooSlow);
        assert!(menu.given_up() && !menu.show(1));
        unsafe { CloseHandle(ev) };
    }

    /// The message about a menu that did not come must not appear over the work in another program.
    #[test]
    fn the_person_went_on_in_another_program() {
        let ev = event();
        let end = |fronts: [Option<bool>; 2]| {
            let asked = std::cell::Cell::new(0);
            wait_while(ev, &Wanted::default(), (0, 0), 60, || fronts[asked.replace(1)])
        };
        assert_eq!(end([Some(true), Some(false)]), Waited::NotWanted);
        assert_eq!(end([Some(true), Some(true)]), Waited::TooSlow);
        assert_eq!(end([Some(true), None]), Waited::TooSlow, "a moment in which nobody is in front says nothing");
        assert_eq!(end([Some(false), Some(false)]), Waited::TooSlow, "a click on the desktop while another program is in front");
        unsafe { CloseHandle(ev) };
    }

    #[test]
    fn only_one_of_them_is_first() {
        for _ in 0..300 {
            let (menu, start) = (Arc::new(Wanted::default()), Arc::new(Barrier::new(2)));
            let (m, s) = (Arc::clone(&menu), Arc::clone(&start));
            let worker = std::thread::spawn(move || { s.wait(); m.show(7) });
            start.wait();
            let gone = menu.give_up();
            assert_ne!(worker.join().unwrap(), gone);
        }
    }

    /// A window of this thread with one click with the right button in its queue.
    fn clicked() -> (windows_sys::Win32::Foundation::HWND, (i32, i32)) {
        unsafe {
            let h = CreateWindowExW(0, crate::w("STATIC").as_ptr(), std::ptr::null(), WS_POPUP, 40, 30, 9, 9, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
            assert!(!h.is_null());
            let inside = (3 << 16) | 5; // 5 from the left, 3 from the top
            PostMessageW(h, WM_RBUTTONDOWN, 0, inside);
            PostMessageW(h, WM_RBUTTONUP, 0, inside);
            (h, (45, 33))
        }
    }

    fn queued(m: u32) -> bool {
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), m, m, PM_NOREMOVE) != 0 }
    }

    #[test]
    fn an_open_menu_ends_when_another_program_stays_in_front() {
        let ends = |front: fn(u32) -> Option<bool>| unsafe {
            let (ev, (h, at), menu, asked) = (event(), clicked(), Wanted::default(), std::cell::Cell::new(0));
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, h, 0, 0, PM_REMOVE) != 0 {} // the click that opened it
            assert!(menu.show(h as isize));
            std::thread::scope(|s| {
                let ev = ev as usize;
                s.spawn(move || { std::thread::sleep(Duration::from_millis(900)); SetEvent(ev as _) });
                let front = || { asked.set(asked.get() + 1); front(asked.get()) };
                assert_eq!(wait_while(ev as _, &menu, at, 60, front), Waited::Answered);
            });
            let ended = queued(WM_CANCELMODE);
            DestroyWindow(h);
            CloseHandle(ev);
            ended
        };
        assert!(ends(|_| Some(false)) && ends(|n| Some(n < 3)));
        assert!(!ends(|_| Some(true)) && !ends(|_| None) && !ends(|n| Some(n != 3)), "only for a moment");
    }

    #[test]
    fn a_second_click_on_the_same_place_waits_for_the_menu() {
        let ev = event();
        let (h, at) = clicked();
        assert_eq!(wait_while(ev, &Wanted::default(), at, 200, || Some(true)), Waited::TooSlow);
        assert!(!queued(WM_RBUTTONDOWN) && !queued(WM_RBUTTONUP), "it does not come back after the menu");
        unsafe { DestroyWindow(h); CloseHandle(ev); }
    }

    #[test]
    fn a_click_somewhere_else_ends_the_wait_and_is_kept() {
        let ev = event();
        let ((h, at), t) = (clicked(), Instant::now());
        assert_eq!(wait_while(ev, &Wanted::default(), (at.0 + 500, at.1), 20_000, || Some(true)), Waited::NotWanted);
        assert!(t.elapsed() < Duration::from_secs(10));
        assert!(queued(WM_RBUTTONDOWN) && queued(WM_RBUTTONUP));
        unsafe { DestroyWindow(h); CloseHandle(ev); }
    }
}
