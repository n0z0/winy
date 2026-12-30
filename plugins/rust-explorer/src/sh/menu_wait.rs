//! What the window does while the shell's menu is built and shown by a thread of its own.

pub(super) fn wait_menu_event(done_ev: windows_sys::Win32::Foundation::HANDLE, ready: &std::sync::atomic::AtomicBool, cancelled: &std::sync::atomic::AtomicBool, host: &std::sync::atomic::AtomicIsize, timeout_ms: u64) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let started = std::time::Instant::now();
    loop {
        let is_ready = ready.load(Relaxed);
        let wait_ms = if is_ready {
            100u32
        } else {
            let elapsed = started.elapsed().as_millis() as u64;
            if elapsed >= timeout_ms {
                cancelled.store(true, Relaxed);
                return false;
            }
            (timeout_ms - elapsed).min(50) as u32
        };
        let r = unsafe { MsgWaitForMultipleObjects(1, &done_ev, 0, wait_ms, QS_PAINT | QS_TIMER | QS_SENDMESSAGE | QS_KEY | QS_MOUSE) };
        if r == 0 { return true; } // WAIT_OBJECT_0: worker finished
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            // Keep the main window painting and responsive to DWM/SendMessage while QueryContextMenu runs off-thread.
            while PeekMessageW(&mut msg, std::ptr::null_mut(), WM_PAINT, WM_PAINT, PM_REMOVE) != 0 { DispatchMessageW(&msg); }
            while PeekMessageW(&mut msg, std::ptr::null_mut(), WM_TIMER, WM_TIMER, PM_REMOVE) != 0 { DispatchMessageW(&msg); }
            while PeekMessageW(&mut msg, std::ptr::null_mut(), WM_KEYDOWN, WM_KEYDOWN, PM_REMOVE) != 0 {
                if msg.wParam == 0x1B && !ready.load(Relaxed) {
                    cancelled.store(true, Relaxed);
                    return false;
                }
            }
            // The pointer passes over the window while the menu is open. Moves that nobody reads for 5 seconds make Windows take the
            // window for hung and lay one of its own over it, with the old white title bar.
            for m in [WM_MOUSEMOVE, WM_NCMOUSEMOVE, WM_MOUSEWHEEL, WM_MOUSEHWHEEL] {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), m, m, PM_REMOVE) != 0 {}
            }
            // A click beside the menu ends it and then does what it does without a menu. The menu's own thread never hears of it.
            if is_ready && [WM_LBUTTONDOWN, WM_RBUTTONDOWN, WM_MBUTTONDOWN, WM_NCLBUTTONDOWN, WM_NCRBUTTONDOWN].iter()
                .any(|&m| PeekMessageW(&mut msg, std::ptr::null_mut(), m, m, PM_NOREMOVE) != 0)
            {
                PostMessageW(host.load(Relaxed) as _, WM_CANCELMODE, 0, 0);
            }
            let _ = PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
        }
    }
}
