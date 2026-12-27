//! The hourly task also looks after what Winy switched off in Windows (plugins/debloat/src/keep), with updates on or off. Needs no
//! internet. Without that component there is nothing to look after.
use super::*;

fn debloat(arg: &str) -> Option<String> {
    let exe = db_dir().join("debloat.exe");
    if !exe.is_file() {
        return None;
    }
    let o = Command::new(exe).arg(arg).creation_flags(0x0800_0000).output().ok()?;
    if !o.status.success() {
        log(&format!("debloat {arg}: {}", String::from_utf8_lossy(&o.stderr).trim()));
        return None;
    }
    Some(String::from_utf8_lossy(&o.stdout).into_owned())
}

pub(super) fn keep() {
    let Some(text) = debloat("--keep") else { return };
    // a debloat.exe from before `--keep` prints what it would change: nothing of that begins with @
    for line in text.lines().filter_map(|l| l.strip_prefix('@')) {
        log(&format!("privacy: {line}"));
        if let Some(what) = line.strip_prefix("again ") {
            event(Event::Again, &format!("Windows settings that send data were on again and have been switched off: {what}"));
        }
    }
}

/// For `audit --json`. None: the component is not installed, or it is too old to say.
pub(super) fn windows() -> Option<String> {
    debloat("--audit").map(|t| t.trim().to_string()).filter(|t| t.starts_with('{') && t.ends_with('}'))
}
