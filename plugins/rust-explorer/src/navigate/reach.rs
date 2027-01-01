//! Going to a folder that was typed or picked; one in the network when its server has answered.
use super::*;
use std::cell::RefCell;

/// What a folder in the network is asked for.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum For {
    /// It was typed or picked: the tab in front goes there.
    Going,
    /// The tab at this place was clicked: it comes to the front.
    Tab(usize),
    /// It belongs to the tab in front, which shows This PC until then.
    Front,
}

/// The server's answer. Ok: what to show, `dir` or the nearest folder above it when that is gone.
pub(crate) struct Reached { request: u32, dir: PathBuf, what: For, result: std::io::Result<PathBuf> }

thread_local!(static WAITS: RefCell<Option<(u32, usize, PathBuf)>> = const { RefCell::new(None) });

/// The place of the tab that waits for its server, or that could not be brought to the front.
pub(super) fn waiting() -> Option<usize> {
    let (request, i, dir) = WAITS.with_borrow(|w| w.clone())?;
    if wm::NETWORK_NAV.is_live(request) { place_of(i, &dir) } else { None }
}

/// The tab behind the one in front that was at `i` with `dir`, should others have come or gone since.
pub(super) fn place_of(i: usize, dir: &Path) -> Option<usize> {
    ST.with_borrow(|st| {
        let it = |&i: &usize| i != st.active && st.tabs.get(i).is_some_and(|t| t.dir == dir);
        Some(i).filter(it).or_else(|| (0..st.tabs.len()).find(it))
    })
}

/// Tab `i` is about to go: nobody waits for its server any more.
pub(super) fn forget(i: usize) { if waiting() == Some(i) { wm::NETWORK_NAV.bump(); } }

pub(super) fn in_network(p: &Path) -> bool { unc_server(p).is_some() || unc_share(p).is_some() || mapped(p) }

/// Opens `p` from the address bar or the left pane: network paths connect on a worker (the server and the login box
/// can wait), virtual/portable/archive folders load directly, bare commands like `cmd` or `code .` run in the current
/// folder, and everything else opens right away (`go`).
pub(crate) fn open_path(h: HWND, p: PathBuf) {
    if !mapped(&p) && connect(h, &p, For::Going) { return; }
    wm::NETWORK_NAV.bump();
    if this_pc(&p) || is_bin(&p) || sh::is_portable(&p) || zipx::split_zip(&p).is_some() || p.is_dir() || !run_address_cmd(h, &p.to_string_lossy(), &cur_dir()) {
        go(h, p);
    }
}

/// Asks on a worker for a folder in the network; `reached` goes on with the answer. False: it is none.
pub(super) fn connect(h: HWND, dir: &Path, what: For) -> bool {
    if !in_network(dir) { return false; }
    let (request, hw, dir) = (wm::NETWORK_NAV.bump(), h as usize, dir.to_path_buf()); // HWND is not Send
    WAITS.set(if let For::Tab(i) = what { Some((request, i, dir.clone())) } else { None });
    std::thread::spawn(move || {
        if !wm::NETWORK_NAV.is_live(request) { return; }
        let in_zip = || zipx::split_zip(&dir).is_some(); // shown like a folder, but none for Windows
        let answer = match (unc_server(&dir), unc_share(&dir)) {
            (Some(server), _) => net_list_shares(hw as HWND, &server),
            (_, Some(share)) if !exact::is_dir(&dir) && !in_zip() => {
                if !wm::NETWORK_NAV.is_live(request) { return; } // the share probe may have waited
                net_connect(hw as HWND, &dir, &share).or_else(|e| if in_zip() { Ok(()) } else { Err(e) })
            }
            _ if what == For::Going || in_zip() => Ok(()), // already accessible; no login needed
            _ => exact::read_dir(&dir).map(|_| ()), // as the list reads it
        };
        let result = match answer {
            Ok(()) => Ok(dir.clone()),
            Err(e) if what != For::Going && matches!(e.raw_os_error(), Some(2 | 3)) => above_in_network(&dir).ok_or(e), // not found
            Err(e) => Err(e),
        };
        let _ = wm::NET.post(hw as isize, Reached { request, dir, what, result });
    });
    true
}

/// The nearest folder above that is there, no further than the share or the drive.
fn above_in_network(dir: &Path) -> Option<PathBuf> {
    dir.ancestors().skip(1).take_while(|p| unc_share(p).is_some() || mapped(p)).find(|p| exact::is_dir(p)).map(Path::to_path_buf)
}

pub(crate) fn reached(h: HWND, r: Reached) {
    if !wm::NETWORK_NAV.is_live(r.request) { return; }
    match (r.result, r.what) {
        (Ok(show), For::Tab(i)) => choose::tab_answered(h, i, &r.dir, show),
        (Ok(show), _) => go(h, show),
        (Err(e), _) if e.raw_os_error() == Some(ERROR_CANCELLED as i32) => (),
        (Err(e), _) => {
            let header = tf!("Не удалось открыть «{}»", "Couldn't open \u{201C}{}\u{201D}", ja: "「{}」を開けませんでした", pt: "Não foi possível abrir \u{201C}{}\u{201D}", zh: "无法打开「{}」", es: "No se pudo abrir «{}»", de: "„{}“ konnte nicht geöffnet werden", fr: "Impossible d’ouvrir « {} »", tr: "\u{201C}{}\u{201D} açılamadı", tw: "無法開啟「{}」", uk: "Не вдалося відкрити «{}»", id: "\u{201C}{}\u{201D} tidak bisa dibuka", r.dir.to_string_lossy());
            let message = format!("{header}\n\n{e}");
            let again = unsafe { MessageBoxW(h, w(&message).as_ptr(), w("Winy Explorer").as_ptr(), MB_RETRYCANCEL | MB_ICONWARNING | MB_DEFBUTTON2) } == IDRETRY;
            if again && wm::NETWORK_NAV.is_live(r.request) { connect(h, &r.dir, r.what); }
        }
    }
}
