//! Where the window of one more job goes, so that none hides another.
use windows_sys::Win32::Foundation::RECT;

/// In the middle of `area`, else the nearest free place below or above it, then beside it. With no free place left: a step aside.
pub(super) fn free(area: &RECT, (w, h): (i32, i32), taken: &[RECT], gap: i32) -> (i32, i32) {
    let middle = (area.left + (area.right - area.left - w) / 2, area.top + (area.bottom - area.top - h) / 2);
    let steps = [0, 1, -1, 2, -2, 3, -3];
    let places = steps.iter().flat_map(|sx| steps.iter().map(move |sy| (middle.0 + sx * (w + gap), middle.1 + sy * (h + gap))));
    let free = |&(x, y): &(i32, i32)| {
        x >= area.left && y >= area.top && x + w <= area.right && y + h <= area.bottom
            && !taken.iter().any(|r| x < r.right && x + w > r.left && y < r.bottom && y + h > r.top)
    };
    // on a laptop there is only room for one: a step aside that no window has taken yet
    let aside = |n: i32| (middle.0 + n * 3 * gap, (middle.1 + n * 3 * gap).min(area.bottom - h).max(area.top));
    places.into_iter().find(free).unwrap_or_else(|| {
        let n = (1..).find(|&n| !taken.iter().any(|r| (r.left, r.top) == aside(n)));
        aside(n.unwrap_or(1))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_of_jobs_do_not_hide_each_other() {
        let area = RECT { left: 0, top: 40, right: 1920, bottom: 1080 };
        let mut taken = vec![];
        for n in 0..9 {
            let (x, y) = free(&area, (500, 236), &taken, 12);
            let r = RECT { left: x, top: y, right: x + 500, bottom: y + 236 };
            assert!(x >= 0 && y >= 40 && r.right <= 1920 && r.bottom <= 1080, "{n}");
            assert!(!taken.iter().any(|t: &RECT| r.left < t.right && r.right > t.left && r.top < t.bottom && r.bottom > t.top), "{n}");
            taken.push(r);
        }
        assert_eq!((taken[0].left, taken[0].top), (710, 442), "the first in the middle");
        assert!(taken[1].left == 710 && taken[1].top > taken[0].bottom);
        taken.remove(0);
        assert_eq!(free(&area, (500, 236), &taken, 12), (710, 442), "a place that is free again");
    }

    #[test]
    fn a_full_screen_still_gives_a_place() {
        let area = RECT { left: 0, top: 0, right: 800, bottom: 400 };
        let first = free(&area, (500, 236), &[], 12);
        let taken = [RECT { left: first.0, top: first.1, right: first.0 + 500, bottom: first.1 + 236 }];
        let second = free(&area, (500, 236), &taken, 12);
        assert!(second != first && second.1 >= 0 && second.1 + 236 <= 400);
    }

    #[test]
    fn on_a_laptop_the_third_does_not_lie_on_the_second() {
        let area = RECT { left: 0, top: 0, right: 1366, bottom: 728 };
        let at = |(x, y): (i32, i32)| RECT { left: x, top: y, right: x + 500, bottom: y + 236 };
        let second = free(&area, (500, 236), &[at(free(&area, (500, 236), &[], 12))], 12);
        assert_ne!(free(&area, (500, 236), &[at(second)], 12), second, "the first has closed");
    }
}
