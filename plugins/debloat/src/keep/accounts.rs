//! The settings below HKCU for everybody on this PC. Accounts that are signed in have their part of the registry open, so the hourly
//! check reaches each of them within an hour of a sign-in, and new ones start from Windows' own template, C:\Users\Default.
//! The file of an account that is not signed in is left alone: a sign-in at that moment would get an empty profile.
use super::own::{Item, State, decide};
use crate::{
    catalog::regs,
    probe::{Val, data_dir, reg_val, reg_set},
};
use std::{fs, path::PathBuf};
use winy_common::{hive, reg};

const PROFILES: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
pub(crate) const TEMPLATE: &str = "template";

pub(crate) fn journal() -> PathBuf {
    data_dir().join("undo-accounts.txt")
}

/// (`Software\...`, value, data)
pub(crate) fn wanted() -> Vec<(&'static str, &'static str, u32)> {
    regs().into_iter().filter_map(|(k, v, d, _)| Some((k.strip_prefix(r"HKCU\")?, v, d))).collect()
}

/// A person's account, not one of Windows itself: local or domain, or Microsoft Entra.
pub(crate) fn person(sid: &str) -> bool {
    reg::valid_sid(sid) && (sid.starts_with("S-1-5-21-") || sid.starts_with("S-1-12-1-"))
}

pub(crate) fn signed_in() -> Vec<String> {
    reg::subkeys("HKU").into_iter().filter(|s| person(s)).collect()
}

/// Everybody with a profile here.
pub(crate) fn everybody() -> Vec<String> {
    reg::subkeys(PROFILES).into_iter().filter(|s| person(s)).collect()
}

/// `%SystemDrive%\Users\Default` or a folder of an account.
fn folder(key: &str, value: &str) -> Option<PathBuf> {
    let text = reg::get_text(key, value)?;
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let text = match text.get(..13) {
        Some(p) if p.eq_ignore_ascii_case("%SystemDrive%") => format!("{drive}{}", &text[13..]),
        _ => text,
    };
    Some(PathBuf::from(text))
}

pub(crate) fn profile(sid: &str) -> Option<PathBuf> {
    folder(&format!(r"{PROFILES}\{sid}"), "ProfileImagePath")
}

/// The settings below `root` (`HKU\<sid>`) that are not as wanted. A value of another type is not ours to change.
pub(crate) fn differ(root: &str) -> Vec<Item> {
    wanted()
        .into_iter()
        .filter(|(k, v, d)| !matches!(reg_val(&format!(r"{root}\{k}"), v), Val::Dword(x) if x == *d) && reg_val(&format!(r"{root}\{k}"), v) != Val::Other)
        .map(|(k, v, _)| format!("{k}|{v}"))
        .collect()
}

/// Writes down the old value and sets the new one. `who`: the name in the journal.
fn set(root: &str, who: &str, items: &[Item], log: &mut dyn FnMut(&str) -> bool) -> u32 {
    let mut failed = 0;
    for (k, v, d) in wanted().into_iter().filter(|(k, v, _)| items.iter().any(|i| i.split_once('|') == Some((k, v)))) {
        let key = format!(r"{root}\{k}");
        let old = match reg_val(&key, v) {
            Val::Dword(x) => x.to_string(),
            _ => "-".into(),
        };
        failed += !(log(&format!("{who}|{k}|{v}|{old}")) && reg_set(&key, v, d)) as u32;
    }
    failed
}

/// Returns how many accounts got settings, and how many settings could not be set.
pub(crate) fn everyone(state: &mut State, windows: &str, log: &mut dyn FnMut(&str) -> bool) -> (u32, u32) {
    let (mut touched, mut failed) = (0, 0);
    let all = wanted().len();
    for sid in signed_in() {
        let root = format!(r"HKU\{sid}");
        // its registry is open but still being put together: next hour
        if !reg::exists(&format!(r"{root}\Software\Microsoft\Windows\CurrentVersion"), None) {
            continue;
        }
        let (now, account) = decide(state.accounts.get(&sid), windows, &differ(&root), all);
        failed += set(&root, &sid, &now, log);
        touched += !now.is_empty() as u32;
        state.accounts.insert(sid, account);
    }
    if state.accounts.get(TEMPLATE).is_none_or(|a| a.windows != windows) {
        if let Some(file) = folder(PROFILES, "Default").map(|f| f.join("NTUSER.DAT")).filter(|f| f.is_file()) {
            let done = hive::with(&file, "winy-template", |root| {
                let now = differ(root);
                (set(root, TEMPLATE, &now, log), !now.is_empty())
            });
            if let Some((f, any)) = done {
                failed += f;
                touched += any as u32;
                state.accounts.insert(TEMPLATE.into(), super::own::Account { windows: windows.into(), ..Default::default() });
            }
        }
    }
    (touched, failed)
}

/// One line of the journal: account, key, value, what it was before. Only what Winy sets itself: the file could have been planted.
pub(crate) fn parse(line: &str) -> Option<(&str, &str, &str, Option<u32>)> {
    let f: Vec<&str> = line.split('|').collect();
    let [who, key, value, old] = f.as_slice() else { return None };
    let ours = wanted().iter().any(|(k, v, _)| k == key && v == value);
    let old = if *old == "-" { None } else { Some(old.parse().ok()?) };
    (ours && (*who == TEMPLATE || person(who))).then_some((*who, *key, *value, old))
}

/// Puts back what each account had. Here a person takes Winy's settings away on purpose, so files of accounts that are not signed
/// in are opened too. An account that no longer exists needs nothing.
pub(crate) fn undo() -> Result<(), String> {
    let text = fs::read_to_string(journal()).unwrap_or_default();
    let lines: Vec<_> = text.lines().filter_map(parse).collect();
    let mut who: Vec<&str> = lines.iter().map(|l| l.0).collect();
    who.sort();
    who.dedup();
    let mut left = vec![];
    for w in who {
        let back = |root: &str| {
            // the oldest entry of a setting comes last here and wins
            lines.iter().rev().filter(|l| l.0 == w).fold(true, |ok, (_, k, v, old)| {
                let key = format!(r"{root}\{k}");
                (match old {
                    Some(d) => reg_set(&key, v, *d),
                    None => reg::delete_value(&key, v),
                }) && ok
            })
        };
        let file = if w == TEMPLATE { folder(PROFILES, "Default") } else { profile(w) }.map(|f| f.join("NTUSER.DAT")).filter(|f| f.is_file());
        let ok = if w != TEMPLATE && reg::exists(&format!(r"HKU\{w}"), None) { back(&format!(r"HKU\{w}")) } else { file.is_none_or(|f| hive::with(&f, "winy-undo", back) == Some(true)) };
        if !ok {
            left.push(w);
        }
    }
    if !left.is_empty() {
        return Err(format!("{}: {}", journal().display(), left.join(", ")));
    }
    let _ = fs::remove_file(journal());
    Ok(())
}
