//! A tab comes to the front: by a click, from the list of all tabs, or because the one before it is gone.
use super::*;
use super::reach::For;
use super::tabs::{restore_tab_view, save_tab_view};

pub(super) fn load_tab(h: HWND, i: usize) {
    ui::tab_came();
    wm::NETWORK_NAV.bump();
    let dir = ST.with_borrow(|st| st.tabs[i].dir.clone());
    if load_or_near(h, &dir) { restore_tab_view(i); }
}

/// Shows `dir`. A folder that is gone (deleted, its stick taken out) makes way for the nearest one above it, as in Windows: a tab that
/// stayed on it could not be brought to the front, only closed. False: another folder is shown.
pub(crate) fn load_or_near(h: HWND, dir: &Path) -> bool {
    if load(h, dir.to_path_buf()) { return true; }
    if reach::in_network(dir) {
        // Back leads to it, should the server stay away; now it signs in, or a box says what is wrong
        ST.with_borrow_mut(|st| if let Some(t) = st.tabs.get_mut(st.active) { t.hist.visit(dir.to_path_buf()); });
        load(h, THIS_PC.into());
        reach::connect(h, dir, For::Front);
        return false;
    }
    let above = above(dir);
    // the drive is asked first: without it none of its folders is there
    let near = above.last().is_some_and(|drive| drive.is_dir()) && above.into_iter().any(|p| load(h, p));
    if !near { load(h, THIS_PC.into()); }
    false
}

/// The folders above `dir`, the nearest first and the drive last.
fn above(dir: &Path) -> Vec<PathBuf> {
    std::iter::successors(up_target(dir), |p| up_target(p)).take_while(|p| !this_pc(p)).collect()
}

/// Brings tab `i` to the front. One on a folder in the network when its server has answered: until then the window stays usable, and
/// when it does not the tab stays as it is.
pub(crate) fn tab_select(h: HWND, i: usize) {
    let (front, dir) = ST.with_borrow(|st| (st.active, st.tabs[i].dir.clone()));
    if front == i {
        ui::tab_came(); // the wheel may have moved the bar away from it
        tab_text(ST.with_borrow(|st| st.tab), 0, "", false);
        if reach::waiting().is_some() { wm::NETWORK_NAV.bump(); } // back from a tab that is waited for
        if ui::searching() { load_or_near(h, &dir); } // found or recent files are shown: back to the tab's folder
        return;
    }
    let listed = unc_server(&dir).is_some_and(|s| shares_known(&s));
    if listed || !reach::connect(h, &dir, For::Tab(i)) { to_front(h, i); }
}

/// The same at once, whatever its folder is.
pub(super) fn to_front(h: HWND, i: usize) {
    save_tab_view();
    ST.with_borrow_mut(|st| st.active = i);
    load_tab(h, i);
}

/// The server of the tab clicked at `i` has answered: it shows `show`, which is `dir` unless that is gone.
pub(super) fn tab_answered(h: HWND, i: usize, dir: &Path, show: PathBuf) {
    let Some(i) = reach::place_of(i, dir) else { return }; // closed meanwhile
    ST.with_borrow_mut(|st| st.tabs[i].set_dir(show));
    to_front(h, i);
}

/// A tab was clicked, or picked with its key: the keyboard goes to the list, wherever it was.
pub(crate) fn tab_pick(h: HWND, i: usize) {
    unsafe { SetFocus(ST.with_borrow(|st| st.list)) };
    tab_select(h, i);
}

/// The tab after the one in front, or after one that waits for its server: that would be asked for again and again. `first`: the key was
/// pressed, not held.
pub(crate) fn tab_next(h: HWND, first: bool) {
    let waits = reach::waiting();
    let (next, count) = ST.with_borrow(|st| (waits.unwrap_or(st.active) + 1, st.tabs.len()));
    if count > 1 && (first || waits.is_none()) { tab_pick(h, next % count); }
}

/// All tabs by name, under the arrow that the bar has while there is no room for them: the one picked comes to the front.
pub(crate) fn tab_list(h: HWND) {
    let (dirs, active) = ST.with_borrow(|st| (st.tabs.iter().map(|t| t.dir.clone()).collect::<Vec<_>>(), st.active));
    let picked = unsafe {
        let m = CreatePopupMenu();
        for (i, name) in ui::tab_names(&dirs).iter().enumerate() { menu::item(m, i + 1, "\u{E8B7}", name, i == active); }
        menu::track_at(h, m, ui::all_tabs_anchor())
    };
    let count = ST.with_borrow(|st| st.tabs.len()); // a folder may have come while it was open
    if picked > 0 && picked as usize <= count { tab_pick(h, picked as usize - 1); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_is_gone_makes_way_for_one_above() {
        let up = |p: &str| above(Path::new(p)).iter().map(|p| p.display().to_string()).collect::<Vec<_>>();
        assert_eq!(up(r"C:\a\b\c"), [r"C:\a\b", r"C:\a", r"C:\"]);
        for none in [r"E:\", "", THIS_PC] { assert!(up(none).is_empty(), "{none}"); }
    }
}
