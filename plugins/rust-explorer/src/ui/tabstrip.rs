//! Which tabs the bar shows, and how wide. They share the room down to `LEAST`; when that is not enough the bar shows a part of them,
//! always with the one in front: the wheel moves it along, and the arrow at its end lists them all.
use super::*;

const MOST: i32 = 220;
const LEAST: i32 = 76; // the first letters of the name and, on the tab in front, its cross
const GAP: i32 = 4;
/// Room for the plus, and for the arrow beside it while there are more tabs than places.
const PLUS_W: i32 = 36;
const ARROW_W: i32 = 30;

/// `shown` of the tabs, `wide` each, from the tab `first` on; `end`: where the plus stands. `more`: there are others.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Part { pub(crate) wide: i32, pub(crate) first: usize, pub(crate) shown: usize, pub(crate) end: i32, pub(crate) more: bool }

/// What of `n` tabs fits into `room`, and whether that leaves some out.
fn part(room: i32, n: usize) -> (i32, usize, bool) {
    let (n, gap) = (n.max(1), sc(GAP));
    let places = |room: i32| (room / (sc(LEAST) + gap)).max(1) as usize;
    let more = n > places(room - sc(PLUS_W));
    let room = room - sc(PLUS_W) - if more { sc(ARROW_W) } else { 0 };
    let shown = n.min(places(room));
    ((room / shown as i32 - gap).clamp(sc(44), sc(MOST)), shown, more)
}

/// The first tab shown so that the one in front is among them; the bar moves no further than it must.
fn reveal(first: usize, shown: usize, active: usize) -> usize {
    if active < first { active } else if active >= first + shown { active + 1 - shown } else { first }
}

thread_local! {
    static FIRST: Cell<usize> = const { Cell::new(0) };
    /// Another tab came to the front: the bar moves to it, once.
    static CAME: Cell<bool> = const { Cell::new(true) };
    /// The number of tabs, and how many were shown.
    static SEEN: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    static WHEEL: Cell<i32> = const { Cell::new(0) };
}

pub(crate) fn came() { CAME.set(true); }

/// The places of `n` tabs from `left` on, in the height `y`: of those not shown, a place without width at the end they are beyond.
/// `active`: the one in front, None while the window cannot be asked.
pub(crate) fn tabs(left: i32, room: i32, y: (i32, i32), n: usize, active: Option<usize>) -> (Vec<RECT>, Part) {
    let (wide, shown, more) = part(room, n);
    // a minimized window has no room: there nothing is to be seen, and the bar stays where it is
    if let Some(active) = active.filter(|_| room > 0) {
        let other = SEEN.replace((n, shown)).1 != shown;
        let first = if CAME.take() || other { reveal(FIRST.get(), shown, active) } else { FIRST.get() };
        FIRST.set(first.min(n.max(1) - shown));
    }
    let first = FIRST.get().min(n.max(1) - shown);
    let place = |i: usize| left + (i as i32) * (wide + sc(GAP));
    let tabs = (0..n).map(|i| match i.checked_sub(first) {
        None => rc(-1, y.0, -1, y.1),
        Some(k) if k >= shown => rc(place(shown), y.0, place(shown), y.1),
        Some(k) => rc(place(k), y.0, place(k) + wide, y.1),
    }).collect();
    (tabs, Part { wide, first, shown, end: place(shown), more })
}

/// The wheel over the bar: one tab further a notch. False: all of them are shown.
pub(crate) fn wheel(delta: i32) -> bool {
    let (n, shown) = SEEN.get();
    let sum = WHEEL.get() + delta; // a touchpad sends parts of a notch
    WHEEL.set(sum % 120);
    let most = n.saturating_sub(shown);
    FIRST.set(FIRST.get().saturating_add_signed(-(sum / 120) as isize).min(most));
    most > 0
}

/// The names for the list of all tabs; of folders with the same name also where they are.
pub(crate) fn names(dirs: &[PathBuf]) -> Vec<String> {
    let names: Vec<String> = dirs.iter().map(label).collect();
    dirs.iter().zip(&names).map(|(d, n)| match d.parent().filter(|p| !p.as_os_str().is_empty() && names.iter().filter(|o| *o == n).count() > 1) {
        Some(p) => format!("{n}  ({})", p.display()),
        None => n.clone(),
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starts(n: usize, active: usize, room: i32) -> (Vec<RECT>, Part) { tabs(12, room, (8, 36), n, Some(active)) }

    #[test]
    fn few_tabs_are_wide_and_all_of_many_can_be_had() {
        for dpi in [96, 120, 144, 192] {
            set_dpi(dpi);
            let room = sc(802);
            for n in 1..=150 {
                for active in [0, n / 2, n - 1] {
                    came();
                    let (t, p) = starts(n, active, room);
                    assert_eq!(p.more, p.shown < n);
                    assert!(p.wide >= sc(LEAST) && p.wide <= sc(MOST), "{n} tabs are {} wide", p.wide);
                    assert!(t[active].right - t[active].left == p.wide, "tab {active} of {n} is in front and not to be seen");
                    assert_eq!(t.iter().filter(|t| t.right > t.left).count(), p.shown);
                    assert_eq!(t[p.first + p.shown - 1].right + sc(GAP), p.end);
                    assert!(p.end + sc(PLUS_W) + if p.more { sc(ARROW_W) } else { 0 } <= 12 + room, "{n} tabs end at {}", p.end);
                }
            }
        }
        set_dpi(96);
    }

    #[test]
    fn the_bar_moves_no_further_than_it_must() {
        assert_eq!([reveal(4, 5, 3), reveal(4, 5, 4), reveal(4, 5, 8), reveal(4, 5, 9), reveal(0, 1, 0)], [3, 4, 4, 5, 0]);
    }

    #[test]
    fn the_wheel_shows_the_others_until_another_tab_is_in_front() {
        set_dpi(96);
        let first = |active| starts(20, active, 802).1.first;
        came();
        assert_eq!(first(0), 0);
        assert!(wheel(-240) && first(0) == 2);
        assert!(wheel(-60) && first(0) == 2 && wheel(-60) && first(0) == 3);
        wheel(120 * 99);
        assert_eq!(first(0), 0);
        wheel(-120 * 99);
        let Part { first: end, shown, .. } = starts(20, 0, 802).1;
        assert_eq!(end + shown, 20);
        assert_eq!(starts(20, 0, -40).1.shown, 1); // minimized, and back
        assert_eq!(tabs(12, 802, (8, 36), 1, None).1.first, 0); // not to be asked
        assert_eq!(first(0), end);
        assert_eq!(starts(19, 0, 802).1.first, end - 1); // one was closed: the others stay where they are, as far as they go
        came();
        assert_eq!(first(1), 1);
        starts(3, 0, 802);
        assert!(!wheel(-120) && starts(3, 0, 802).1.first == 0);
    }

    #[test]
    fn folders_of_the_same_name_are_told_apart() {
        assert_eq!(names(&[r"C:\a\src".into(), r"C:\b\src".into(), r"C:\b".into(), THIS_PC.into()]), [r"src  (C:\a)", r"src  (C:\b)", "b", pc_label()]);
    }
}
