//! Firefox asks a local program before an upload when its policy `ContentAnalysis` says so, on every edition of Windows. Only uploads:
//! what is typed, pasted, printed or downloaded is not asked about.
use super::PIPE;
use crate::reg;

const FIREFOX: &str = r"HKLM\SOFTWARE\Policies\Mozilla\Firefox";
const KEY: &str = r"HKLM\SOFTWARE\Policies\Mozilla\Firefox\ContentAnalysis";
const POINTS: [(&str, u32); 6] = [("FileUpload", 1), ("DragAndDrop", 1), ("Clipboard", 0), ("ClipboardCopy", 0), ("Download", 0), ("Print", 0)];
/// 1: warn, and let the person choose. For the case that Winy does not run or takes too long.
const VALUES: [(&str, u32); 7] = [("Enabled", 1), ("IsPerUser", 0), ("DefaultResult", 1), ("TimeoutResult", 1), ("AgentTimeout", 20), ("MaxConnectionsCount", 4), ("ShowBlockedResult", 1)];

/// None: no policy. Some(false): somebody else's, which stays as it is.
pub fn ours() -> Option<bool> {
    reg::get_text(KEY, "PipePathName").map(|p| p == PIPE).or_else(|| reg::exists(KEY, None).then_some(false))
}

/// Needs administrator rights. Firefox follows at its next start.
pub fn set(on: bool) -> Result<(), String> {
    match (on, ours()) {
        (_, Some(false)) => return if on { Err("Firefox already asks another program (policy ContentAnalysis)".into()) } else { Ok(()) },
        (false, None) => return Ok(()),
        _ => {}
    }
    let mut ok = true;
    if on {
        // the name first: with it the rest is known as ours when this stops halfway
        ok &= reg::set_text(KEY, "PipePathName", PIPE) && reg::set_text(KEY, "AgentName", "Winy");
        ok &= POINTS.iter().all(|(p, v)| reg::set_dword(&format!(r"{KEY}\InterceptionPoints\{p}"), "Enabled", *v));
        ok &= VALUES.iter().all(|(n, v)| reg::set_dword(KEY, n, *v));
    } else {
        for (p, _) in POINTS {
            let point = format!(r"{KEY}\InterceptionPoints\{p}");
            ok &= reg::delete_value(&point, "Enabled") && reg::delete_empty_key(&point);
        }
        ok &= reg::delete_empty_key(&format!(r"{KEY}\InterceptionPoints"));
        ok &= VALUES.iter().map(|v| v.0).chain(["AgentName", "PipePathName"]).all(|n| reg::delete_value(KEY, n)) && reg::delete_empty_key(KEY);
        // other rules for Firefox keep its key
        let _ = reg::delete_empty_key(FIREFOX) && reg::delete_empty_key(r"HKLM\SOFTWARE\Policies\Mozilla");
    }
    if ok { Ok(()) } else { Err("the policy of Firefox could not be changed".into()) }
}
