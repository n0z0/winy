//! What the updater found out last, for the windows of everybody.
use std::{io, path::PathBuf};

/// The updater writes as SYSTEM: into the folder that only administrators can change. A window without those rights that looked for a new
/// version itself writes next to the shared settings (older versions put everything there). The newer one counts; both are only shown.
pub(super) fn places(name: &str) -> [PathBuf; 2] {
    let data = PathBuf::from(crate::launch::program_data_dir());
    [crate::admin_dir::winy().join(name), data.join("Winy").join(name)]
}

/// The text with the highest number (a time) behind `key`. `updater`: only what an updater wrote, windows never do. The older ones wrote
/// next to the shared settings, where everybody may add a file, and the progress decides what the bar offers.
pub(super) fn newest(name: &str, key: &str, updater: bool) -> Option<String> {
    let [admins, shared] = places(name);
    let shared = (!updater || crate::admin_dir::is_from_admin(&shared)).then_some(shared);
    newest_of([Some(admins), shared].into_iter().flatten().filter_map(|f| std::fs::read_to_string(f).ok()), key, super::now_secs())
}

/// A time that is still to come counts as none: the clock was wrong once, or somebody made the file. It would win for good.
fn newest_of(texts: impl Iterator<Item = String>, key: &str, now: u64) -> Option<String> {
    let at = |t: &String| t.lines().find_map(|l| l.strip_prefix(key)?.trim().parse::<u64>().ok()).filter(|&t| t <= now + 600).unwrap_or(0);
    // of two that are equally old the first
    texts.reduce(|a, b| if at(&b) > at(&a) { b } else { a })
}

pub(super) fn write(name: &str, text: &str) -> io::Result<()> {
    let [admins, shared] = places(name);
    if crate::launch::elevated() {
        crate::admin_dir::secure(&crate::admin_dir::winy())?;
        // a program that reads it just now may keep it from being replaced; nobody else can have put a link there
        return crate::style::write_atomic_bytes(&admins, text.as_bytes()).or_else(|_| std::fs::write(&admins, text));
    }
    crate::style::write_atomic_bytes(&shared, text.as_bytes()).or_else(|_| std::fs::write(&shared, text))
}

/// Last recorded updater check state: `(last_check_unix_secs, latest_version_or_empty, last_result_note)`.
pub fn read_update_state() -> (Option<u64>, Option<String>, String) {
    newest("update-state.txt", "checked=", false).map_or((None, None, String::new()), |t| parse(&t))
}

fn parse(text: &str) -> (Option<u64>, Option<String>, String) {
    let (mut checked, mut latest, mut note) = (None, None, String::new());
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("checked=") {
            checked = v.trim().parse::<u64>().ok();
        } else if let Some(v) = line.strip_prefix("latest=") {
            let v = v.trim();
            latest = (!v.is_empty()).then(|| v.to_string());
        } else if let Some(v) = line.strip_prefix("note=") {
            note = v.trim().to_string();
        }
    }
    (checked, latest, note)
}

/// Best-effort: where a program may not write, it keeps the state in memory.
pub fn write_update_state(checked_secs: u64, latest: Option<&str>, note: &str) -> io::Result<()> {
    let clean_note = note.replace(['\r', '\n'], " ");
    write("update-state.txt", &format!("checked={checked_secs}\nlatest={}\nnote={clean_note}\n", latest.unwrap_or("")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newer_of_two_counts() {
        let of = |v: &[&str]| newest_of(v.iter().map(|s| s.to_string()), "checked=", 1000);
        let (old, new) = ("checked=100\nlatest=v0.8.1\nnote=\n", "checked=200\nlatest=\nnote=a b\n");
        assert_eq!(of(&[old, new]).as_deref(), Some(new));
        assert_eq!(of(&[new, old]).as_deref(), Some(new));
        assert_eq!(of(&["nonsense", old]).as_deref(), Some(old));
        assert_eq!(of(&["checked=100\nnote=first", old]).as_deref(), Some("checked=100\nnote=first"));
        assert_eq!(of(&["checked=99999\nnote=the clock was wrong", old]).as_deref(), Some(old));
        assert_eq!(of(&[]), None);
        assert_eq!(parse(new), (Some(200), None, "a b".into()));
        assert_eq!(parse(old).1.as_deref(), Some("v0.8.1"));
    }
}
