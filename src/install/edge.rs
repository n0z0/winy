//! `edge off`: Microsoft Edge goes, by its own installer, and does not come back by itself. `edge back` lifts that; the person then installs it
//! as any other browser. WebView2 is not touched: other programs show their pages with it.
use super::*;
use std::time::Duration;
use i18n::{edge::{self, Hold, STATE}, reg};

/// Without this value Edge refuses to go outside the EU. Its installer has been seen to read the second key, others name the first one.
const DEV: [(&str, &str); 2] = [("allow", r"HKLM\SOFTWARE\Microsoft\EdgeUpdateDev"), ("allow32", r"HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdateDev")];
const ALLOW: &str = "AllowUninstall";
const NONE: &str = "-";

/// From here on Winy keeps Edge away. Microsoft's own rule against installing it counts only on PCs of a company domain, so it is not used.
fn lock() -> Result<(), String> {
    // the first time only: later the values are already Winy's
    if !edge::away() && !DEV.iter().all(|(name, key)| reg::set_text(STATE, name, &reg::get_text(key, ALLOW).unwrap_or_else(|| NONE.into()))) {
        return Err(format!("{STATE} could not be written"));
    }
    if DEV.iter().all(|(_, key)| reg::set_text(key, ALLOW, "")) { Ok(()) } else { Err("Edge could not be told that it may go".into()) }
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
        reg::delete_value(STATE, name);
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

/// Every hour, as SYSTEM. Updates of Windows bring Edge along, and nothing tells that from a person who installs it: it goes until
/// `edge back`. Only when no other browser is left does it stay.
pub(crate) fn keep_away() {
    if !edge::away() || !edge::here() || !edge::another() {
        return;
    }
    let r = lock().and_then(|_| remove());
    log(&format!("edge: it was back, {}", r.err().unwrap_or_else(|| "removed again".into())));
}
