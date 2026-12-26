//! Moves an install from before v0.8.32, whose programs were called `rust-...` and `rs-...`, to the names of today (the list is
//! `winy_common::renamed`). In this order, so that a cut or a failure at any point leaves something that works, and the next run
//! goes on from there: the new programs are put beside the old ones, then tasks, registry and shortcuts turn to them. The old
//! programs may still be on screen; their folders go once nothing runs from them any more and nothing names them (`tidy`).
//! Component ids, task names, registry state and the user's own data keep their names.
use crate::*;
use winy_common::{
    proc, reg,
    renamed::{MOVED, current, old_name, old_path},
};

fn there(rel: &str) -> bool {
    program_files().join(rel).is_file()
}

/// The program at `rel` is installed, under this name or still under its old one.
pub(crate) fn installed(rel: &str) -> bool {
    there(rel) || MOVED.iter().any(|(old, new)| *new == rel && there(old))
}

fn pending() -> Vec<(&'static str, &'static str)> {
    MOVED.into_iter().filter(|(old, new)| there(old) && !there(new)).collect()
}

/// An old program has no new one yet.
pub(crate) fn waiting() -> bool {
    !pending().is_empty()
}

fn split(rel: &'static str) -> (&'static str, &'static str) {
    rel.split_once('\\').expect("folder and program")
}

/// The folders only the old names used. Winy Files kept its folder.
fn old_dirs() -> Vec<PathBuf> {
    let mut v: Vec<&str> = MOVED.iter().filter(|(old, new)| split(old).0 != split(new).0).map(|(old, _)| split(old).0).collect();
    v.dedup();
    v.into_iter().map(|d| program_files().join(d)).filter(|d| d.is_dir()).collect()
}

/// Ends a program by its name and by the one it had; true when one was running.
pub(crate) fn taskkill(exe: &str) -> bool {
    let end = |n: &str| run("taskkill", &["/f", "/im", n]).is_ok();
    end(exe) | old_name(exe).is_some_and(end)
}

/// Ends whatever runs from `exe`, or from the place it had before.
pub(crate) fn end_exe(exe: &Path) {
    proc::kill_exe(exe);
    if let Some(old) = old_path(&exe.to_string_lossy()) {
        proc::kill_exe(Path::new(&old));
    }
}

/// What an old program kept next to itself: the exported folder bindings, the lists of the disk cleaner's quarantine. The old
/// cleaner can still add to its list until the next sign-in, so lines the new one lacks are added.
fn carry(from: &Path, to: &Path) -> Result<(), String> {
    let at = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    for e in fs::read_dir(from).map_err(|e| at(from, e))?.flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if !src.is_file() || e.file_name().to_string_lossy().to_lowercase().contains(".exe") {
            continue;
        }
        if !dst.exists() {
            fs::copy(&src, &dst).map_err(|e| at(&dst, e))?;
        } else if src.extension().is_some_and(|x| x.eq_ignore_ascii_case("tsv")) {
            let (old, new) = (fs::read_to_string(&src).map_err(|e| at(&src, e))?, fs::read_to_string(&dst).map_err(|e| at(&dst, e))?);
            let more: String = missing_lines(&old, &new);
            if !more.is_empty() {
                fs::OpenOptions::new().append(true).open(&dst).and_then(|mut f| f.write_all(more.as_bytes())).map_err(|e| at(&dst, e))?;
            }
        }
    }
    Ok(())
}

fn missing_lines(old: &str, new: &str) -> String {
    let have: std::collections::HashSet<&str> = new.lines().collect();
    let gap = if new.is_empty() || new.ends_with('\n') { "" } else { "\n" };
    let more: String = old.lines().filter(|l| !l.is_empty() && !have.contains(l)).map(|l| format!("{l}\n")).collect();
    if more.is_empty() { more } else { format!("{gap}{more}") }
}

/// Puts the new programs beside the old ones and turns everything of the system to them. Nothing to do on most PCs: then this
/// looks at a dozen paths and returns.
pub(crate) fn move_names() -> Result<(), String> {
    let todo = pending();
    if !todo.is_empty() {
        // Winy Files is the file manager under a name of its own
        let payload = |new: &'static str| if split(new).1 == FILES_EXE { "winy-explorer.exe" } else { split(new).1 };
        let mut need: Vec<&str> = todo.iter().map(|(_, new)| payload(new)).collect();
        need.sort_unstable();
        need.dedup();
        with_payload(&need, |d| {
            for &(old, new) in &todo {
                let (from, dst) = (program_files().join(split(old).0), program_files().join(new));
                let to = program_files().join(split(new).0);
                fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
                if from != to {
                    carry(&from, &to)?; // before the exe: once that is there, the folder counts as moved
                }
                let stage = dst.with_extension("exe.new");
                put(&d.join(payload(new)), &stage)?;
                fs::rename(&stage, &dst).map_err(|e| format!("{}: {e}", dst.display()))?;
            }
            Ok(())
        })?;
        log(&format!("new names: {}", todo.iter().map(|(old, new)| format!("{old} -> {new}")).collect::<Vec<_>>().join(", ")));
    }
    if MOVED.iter().any(|(old, _)| there(old)) { point().map(|_| ()) } else { Ok(()) }
}

/// Users whose registry is loaded: the ones signed in. Not Windows' own accounts.
fn signed_in() -> Vec<String> {
    reg::subkeys("HKU").into_iter().filter(|s| reg::valid_sid(s) && !matches!(s.as_str(), "S-1-5-18" | "S-1-5-19" | "S-1-5-20")).collect()
}

/// Turns tasks, registry and Start menu from the old places to the new ones. Returns how many it had to change.
fn point() -> Result<usize, String> {
    let pf = program_files().display().to_string();
    let to = |s: &str| current(s, &pf, there);
    let (mut n, mut errs) = crate::task::rewrite(|name| matches!(name, "rs-overlay" | "rs-launcher" | "rtaskmgr") || name.starts_with("rs-search"), to);
    let mut keys = vec![TM_KEY.to_string(), RUN_KEY.replacen("HKCU", "HKLM", 1)];
    for sid in signed_in() {
        keys.extend(RX_FOLDERS.iter().map(|k| reg::for_user(&format!(r"{k}\command"), &sid)));
        // the Shell value of an install from before the overlay: a missing program there is a black screen
        keys.extend([RUN_KEY, &WINLOGON_KEY.replacen("HKLM", "HKCU", 1)].map(|k| reg::for_user(k, &sid)));
    }
    for key in keys {
        for (name, ty, data) in reg::values(&key) {
            let Some(new) = reg::text(ty, &data).and_then(|t| to(&t)) else { continue };
            let bytes: Vec<u8> = new.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            match reg::set_value(&key, &name, ty, &bytes) {
                Ok(()) => n += 1,
                Err(code) => errs.push(format!(r"{key}\{name}: {code}")),
            }
        }
    }
    match shortcuts() {
        Ok(k) => n += k,
        Err(e) => errs.push(e),
    }
    if errs.is_empty() { Ok(n) } else { Err(errs.join("; ")) }
}

/// The Start menu entries of all users (their names are ours) and the overlay's. What a person pinned or put on the desktop is
/// theirs: Winy Explorer turns those itself, as that person.
fn shortcuts() -> Result<usize, String> {
    let pf = program_files();
    let names = ["Winy Explorer", "Rust Explorer", "Winy Settings", "Winy Shortcuts", "Task manager"];
    let files: Vec<PathBuf> = names.iter().map(|n| start_lnk(n)).chain([rx_lnk()]).filter(|p| p.is_file()).collect();
    if files.is_empty() {
        return Ok(0);
    }
    let q = |p: &Path| format!("'{}'", p.display().to_string().replace('\'', "''"));
    let pairs: Vec<String> = MOVED.iter().filter(|(_, new)| there(new)).map(|(old, new)| format!("{}={}", q(&pf.join(old)), q(&pf.join(new)))).collect();
    let script = format!(
        "$ErrorActionPreference='Stop'; $w=New-Object -ComObject WScript.Shell; $m=@{{{}}}; $n=0; \
         foreach($f in @({})){{ $s=$w.CreateShortcut($f); $to=$m[$s.TargetPath]; if($to){{ \
         $i=$s.IconLocation; foreach($k in $m.Keys){{ if($i.StartsWith($k+',',[StringComparison]::OrdinalIgnoreCase)){{ $s.IconLocation=$m[$k]+$i.Substring($k.Length) }} }}; \
         $s.TargetPath=$to; $s.Save(); $n++ }} }}; $n",
        pairs.join(";"),
        files.iter().map(|p| q(p)).collect::<Vec<_>>().join(","),
    );
    out("powershell", &["-NoProfile", "-NonInteractive", "-Command", &script])?.trim().parse().map_err(|_| "shortcuts: no answer".to_string())
}

/// Removes the old programs once they are of no use to anybody: the new ones are there, nothing in the system names the old
/// ones, somebody is signed in (else their registry cannot be looked at), and no program from before the update runs. That
/// one would look for the others under the names it knows.
pub(crate) fn tidy() {
    if waiting() || (old_dirs().is_empty() && !MOVED.iter().any(|(old, _)| there(old))) {
        return;
    }
    let users = signed_in();
    let shell_user_away = reg::get_text(RX_STATE, "UserSid").is_some_and(|s| !users.contains(&s));
    if users.is_empty() || shell_user_away || !matches!(point(), Ok(0)) {
        return;
    }
    let pf = format!(r"{}\", program_files().display()).to_lowercase();
    let dirs: Vec<String> = old_dirs().iter().map(|d| format!(r"{}\", d.display()).to_lowercase()).collect();
    let before = |p: &str| dirs.iter().any(|d| p.starts_with(d)) || p.starts_with(&pf) && (p.contains(".exe.old") || MOVED.iter().any(|(old, _)| p == format!("{pf}{old}")));
    if proc::list().into_iter().filter_map(|(id, _)| proc::exe_path(id)).any(|p| before(&p.to_lowercase())) {
        return;
    }
    for (old, new) in MOVED {
        let (from, to) = (program_files().join(split(old).0), program_files().join(split(new).0));
        if from != to && from.is_dir() && to.is_dir() && carry(&from, &to).is_err() {
            return; // the lists are not safe yet: another time
        }
    }
    drop_old();
    log("new names: the old programs are removed");
}

/// After an uninstall: the old programs of what is gone go too, or the next update would take them for a component to move.
pub(crate) fn forget() {
    let gone = pending();
    for (old, _) in &gone {
        proc::kill_exe(&program_files().join(old));
    }
    if !gone.is_empty() {
        drop_files(gone.iter().map(|(old, _)| *old));
        old_dirs().iter().filter(|d| !MOVED.iter().any(|(old, _)| there(old) && program_files().join(split(old).0) == **d)).for_each(|d| drop(fs::remove_dir_all(d)));
    }
}

fn drop_old() {
    drop_files(MOVED.iter().map(|(old, _)| *old));
    for d in old_dirs() {
        if let Err(e) = fs::remove_dir_all(&d) {
            log(&format!("new names: {}: {e}", d.display()));
        }
    }
}

/// A file that is still held is renamed: under its own name it would count as installed.
fn drop_files(rels: impl Iterator<Item = &'static str>) {
    for old in rels.map(|r| program_files().join(r)).filter(|p| p.is_file()) {
        if fs::remove_file(&old).is_err() {
            let _ = fs::rename(&old, old.with_extension("exe.old"));
        }
    }
}
