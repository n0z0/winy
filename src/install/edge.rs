//! `edge off`: Microsoft Edge goes, by its own installer, and does not come back by itself. `edge back` lifts that; the person then installs it
//! as any other browser. WebView2 is not touched: other programs show their pages with it.
use super::*;
use std::time::Duration;
use i18n::{edge::{self, Hold, STATE}, reg};

/// Without this value Edge refuses to go outside the EU. Its installer has been seen to read the second key, others name the first one.
const DEV: [(&str, &str); 2] = [("allow", r"HKLM\SOFTWARE\Microsoft\EdgeUpdateDev"), ("allow32", r"HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdateDev")];
const ALLOW: &str = "AllowUninstall";
/// Keeps its updater from bringing it back.
const RULE: (&str, &str) = (r"HKLM\SOFTWARE\Policies\Microsoft\EdgeUpdate", "Install{56EB18F8-B008-4CBD-B6D2-8C97FE7E9062}");
const NONE: &str = "-";

fn build() -> String {
    i18n::windows_build().to_string()
}

fn lock() -> Result<(), String> {
    // the first time only: later the values are already Winy's
    if !edge::away() {
        let rule = reg::get_dword(RULE.0, RULE.1).map_or(NONE.into(), |v| v.to_string());
        let ok = reg::set_text(STATE, "rule", &rule) && DEV.iter().all(|(name, key)| reg::set_text(STATE, name, &reg::get_text(key, ALLOW).unwrap_or_else(|| NONE.into())));
        if !ok {
            return Err(format!("{STATE} could not be written"));
        }
    }
    let ok = DEV.iter().all(|(_, key)| reg::set_text(key, ALLOW, "")) && reg::set_dword(RULE.0, RULE.1, 0) && reg::set_text(STATE, "build", &build());
    if ok { Ok(()) } else { Err("the rules of Edge could not be set".into()) }
}

fn unlock() {
    if !edge::away() {
        return;
    }
    for (name, key) in DEV {
        match reg::get_text(STATE, name).filter(|v| v != NONE) {
            Some(v) => _ = reg::set_text(key, ALLOW, &v),
            None => _ = reg::delete_value(key, ALLOW) && reg::delete_empty_key(key),
        }
    }
    match reg::get_text(STATE, "rule").and_then(|v| v.parse().ok()) {
        Some(v) => _ = reg::set_dword(RULE.0, RULE.1, v),
        None => _ = reg::delete_value(RULE.0, RULE.1) && reg::delete_empty_key(RULE.0),
    }
    for v in ["allow", "allow32", "rule", "build"] {
        reg::delete_value(STATE, v);
    }
    reg::delete_empty_key(STATE);
}

fn remove() -> Result<(), String> {
    let setup = edge::setup().ok_or("the installer of Edge was not found")?;
    let _ = run("taskkill", &["/f", "/im", "msedge.exe"]);
    let r = run(&setup.to_string_lossy(), &["--uninstall", "--system-level", "--force-uninstall"]);
    for _ in 0..60 {
        if !edge::here() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(500));
    }
    Err(r.err().unwrap_or_else(|| "Windows did not let Edge go".into()))
}

pub(crate) fn off() -> Result<String, String> {
    if !edge::here() {
        lock()?;
        return Ok("Edge is not installed, and stays away".into());
    }
    match edge::hold() {
        Some(Hold::Alone) => return Err("Edge is the only browser: install another one first".into()),
        Some(Hold::Default) => return Err("links open in Edge: choose another browser in the default apps first".into()),
        None => {}
    }
    let before = edge::away();
    lock()?;
    if let Err(e) = remove() {
        if !before {
            unlock();
        }
        return Err(e);
    }
    log("edge: removed");
    Ok("Edge is removed, WebView2 stays".into())
}

pub(crate) fn back() -> Result<String, String> {
    unlock();
    Ok("Edge can be installed again".into())
}

/// Every hour. An upgrade of Windows brings Edge along: it goes again. When the PC has the same Windows as before, a person installed it, and it stays.
pub(crate) fn keep_away() {
    if !edge::away() || !edge::here() {
        return;
    }
    if reg::get_text(STATE, "build").is_some_and(|b| b != build()) && edge::another() {
        let r = lock().and_then(|_| remove());
        log(&format!("edge: came with an upgrade of Windows, {}", r.err().unwrap_or_else(|| "removed again".into())));
    } else {
        unlock();
        log("edge: installed again by hand, it stays");
    }
}
