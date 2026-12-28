//! `winy-office.exe --back`: the way back for who lends the PC. In the account for lending a small button stays in the corner of the
//! screen; a click brings Windows' sign-in screen, with the owner's account chosen (`src/install/lend/handover.rs`). It can be
//! dragged out of the way and hides under a film or a game. `--leave` does what the click does, for the icon on the desktop.
use std::cell::Cell;
use std::ptr::{null, null_mut};
use winy_common::{install::is_fullscreen_or_busy, msg, style, t};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::{LibraryLoader::GetModuleHandleW, RemoteDesktop::{WTS_CURRENT_SESSION, WTSDisconnectSession}, Shutdown::LockWorkStation, Threading::CreateMutexW};
use windows_sys::Win32::UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

const WATCH: usize = 1;
const WM_MOUSELEAVE: u32 = 0x02A3;

thread_local! {
    static HOT: Cell<bool> = const { Cell::new(false) };
    /// Where the pointer took hold of the button, in the window.
    static HELD: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    /// The person has put it somewhere: it stays there.
    static MOVED: Cell<bool> = const { Cell::new(false) };
    static DRAGGED: Cell<bool> = const { Cell::new(false) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn text() -> &'static str {
    t!("Вернуться в мою учётную запись", "Back to my account", ja: "自分のアカウントに戻る", pt: "Voltar à minha conta", zh: "返回我的账户", es: "Volver a mi cuenta", de: "Zurück zu meinem Konto", fr: "Revenir à mon compte", tr: "Hesabıma dön", tw: "返回我的帳戶", uk: "Повернутися до мого облікового запису", ko: "내 계정으로 돌아가기", id: "Kembali ke akun saya")
}

/// Windows' sign-in screen comes up. What is open here stays open behind it.
pub fn leave() {
    unsafe {
        if WTSDisconnectSession(null_mut(), WTS_CURRENT_SESSION, 0) == 0 {
            LockWorkStation();
        }
    }
}

unsafe fn font(dpi: i32) -> HFONT {
    unsafe { CreateFontW(-(15 * dpi / 96), 0, 0, 0, FW_SEMIBOLD as i32, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, wide(style::ui_face()).as_ptr()) }
}

/// As wide as its text, in the lower right corner above the taskbar.
unsafe fn place(h: HWND) {
    unsafe {
        let dpi = GetDpiForWindow(h) as i32;
        let (dc, f) = (GetDC(h), font(dpi));
        let old = SelectObject(dc, f);
        let (s, mut size) = (wide(&label()), SIZE { cx: 0, cy: 0 });
        GetTextExtentPoint32W(dc, s.as_ptr(), s.len() as i32 - 1, &mut size);
        SelectObject(dc, old);
        DeleteObject(f);
        ReleaseDC(h, dc);
        let (w, hh, gap) = (size.cx + 36 * dpi / 96, 42 * dpi / 96, 14 * dpi / 96);
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut r).cast(), 0);
        SetWindowRgn(h, CreateRoundRectRgn(0, 0, w + 1, hh + 1, hh, hh), 1);
        SetWindowPos(h, HWND_TOPMOST, r.right - w - gap, r.bottom - hh - gap, w, hh, SWP_NOACTIVATE);
        InvalidateRect(h, null(), 1);
    }
}

fn label() -> String {
    format!("\u{2190}  {}", text())
}

unsafe fn paint(h: HWND) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(h, &mut ps);
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetClientRect(h, &mut r);
        let p = style::pal();
        let back = if HOT.get() { style::mix(p.accent, p.text, 0.15) } else { p.accent };
        let b = CreateSolidBrush(back);
        FillRect(dc, &r, b);
        DeleteObject(b);
        let f = font(GetDpiForWindow(h) as i32);
        let old = SelectObject(dc, f);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, style::on_accent());
        DrawTextW(dc, wide(&label()).as_ptr(), -1, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, old);
        DeleteObject(f);
        EndPaint(h, &ps);
    }
}

fn at(lp: LPARAM) -> (i32, i32) {
    (lp as i16 as i32, (lp >> 16) as i16 as i32)
}

unsafe fn pointer_moved(h: HWND, lp: LPARAM) {
    unsafe {
        if !HOT.replace(true) {
            TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            InvalidateRect(h, null(), 0);
        }
        let (Some((x, y)), (px, py)) = (HELD.get(), at(lp)) else { return };
        if DRAGGED.get() || (px - x).abs() > 5 || (py - y).abs() > 5 {
            DRAGGED.set(true);
            MOVED.set(true);
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            SetWindowPos(h, null_mut(), p.x - x, p.y - y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER);
        }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_PAINT => paint(h),
            WM_MOUSEMOVE => pointer_moved(h, lp),
            WM_MOUSELEAVE => {
                HOT.set(false);
                InvalidateRect(h, null(), 0);
            }
            WM_LBUTTONDOWN => {
                HELD.set(Some(at(lp)));
                DRAGGED.set(false);
                SetCapture(h);
            }
            WM_LBUTTONUP => {
                ReleaseCapture();
                if HELD.take().is_some() && !DRAGGED.get() {
                    leave();
                }
            }
            WM_CAPTURECHANGED => HELD.set(None),
            // another screen or size: it could be outside now
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                MOVED.set(false);
                place(h);
            }
            WM_SETTINGCHANGE if !MOVED.get() => place(h),
            WM_TIMER => {
                let show = !is_fullscreen_or_busy();
                if show != (IsWindowVisible(h) != 0) {
                    ShowWindow(h, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
                }
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
    }
    0
}

pub fn run() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // held until the program ends: one button is enough
        let one = CreateMutexW(null(), 0, wide(r"Local\Winy-way-back").as_ptr());
        if one.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let (hi, class) = (GetModuleHandleW(null()), wide("WinyWayBack"));
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_HAND), lpszClassName: class.as_ptr(), ..std::mem::zeroed() });
        let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), wide(text()).as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), hi, null());
        if h.is_null() {
            return;
        }
        place(h);
        ShowWindow(h, SW_SHOWNOACTIVATE);
        SetTimer(h, WATCH, 2000, None);
        let mut m = std::mem::zeroed();
        while msg::next(&mut m) {
            DispatchMessageW(&m);
        }
    }
}
