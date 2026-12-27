//! Edge and Chrome ask no program before an upload on a PC of a person, so Winy's extension does it for them (`extension/`): it comes from the
//! store of each browser, and `winy-office.exe` next to the bar answers it. Both only while there are office folders.
use crate::{json, reg};
use std::path::Path;

/// The name by which the extension calls Winy.
pub const HOST: &str = "id.co.if.n0z0.winy";

struct Browser {
    name: &'static str,
    /// The extension in this browser's store. Empty: it is not there yet, and the browser is left alone.
    id: &'static str,
    /// The store shows it to everybody, so Winy can install it. Until then Winy only answers it: those who review it have to see it work.
    public: bool,
    store: &'static str,
    hosts: &'static str,
    rules: &'static str,
}

const BROWSERS: [Browser; 2] = [
    Browser { name: "Chrome", id: "hndgphohgmgbeabanbjfeeeoedhkkdna", public: false, store: "https://clients2.google.com/service/update2/crx", hosts: r"HKLM\SOFTWARE\Google\Chrome\NativeMessagingHosts", rules: r"HKLM\SOFTWARE\Policies\Google\Chrome" },
    Browser { name: "Edge", id: "", public: false, store: "https://edge.microsoft.com/extensionwebstorebase/v1/crx", hosts: r"HKLM\SOFTWARE\Microsoft\Edge\NativeMessagingHosts", rules: r"HKLM\SOFTWARE\Policies\Microsoft\Edge" },
];
pub const POLICY: &str = "ExtensionInstallForcelist";

/// The file that tells a browser which program answers, and to whom.
fn host(exe: &Path, ids: &[&str]) -> String {
    let from: Vec<String> = ids.iter().map(|id| json::text(&format!("chrome-extension://{id}/"))).collect();
    format!("{{\"name\":{},\"description\":\"Winy\",\"path\":{},\"type\":\"stdio\",\"allowed_origins\":[{}]}}", json::text(HOST), json::text(&exe.to_string_lossy()), from.join(","))
}

fn is(entry: &str, id: &str) -> bool {
    !id.is_empty() && entry.split(';').next() == Some(id)
}

/// Whether a browser's list of extensions, as Settings shows it, holds Winy's and no other.
pub fn only_ours(browser: &str, shown: &str) -> bool {
    BROWSERS.iter().any(|b| b.name == browser && shown.split(", ").all(|e| is(e, b.id)))
}

/// Needs administrator rights. `exe`: winy-office.exe. The browsers follow within minutes or at their next start.
pub fn set(on: bool, exe: &Path) -> Result<(), String> {
    let ids: Vec<&str> = BROWSERS.iter().map(|b| b.id).filter(|i| !i.is_empty()).collect();
    if ids.is_empty() {
        return Ok(());
    }
    let file = exe.with_extension("json");
    if on {
        std::fs::write(&file, host(exe, &ids)).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    let mut ok = true;
    for b in BROWSERS.iter().filter(|b| !b.id.is_empty()) {
        let (key, list) = (format!(r"{}\{HOST}", b.hosts), format!(r"{}\{POLICY}", b.rules));
        let now: Vec<(String, String)> = reg::values(&list).into_iter().filter_map(|(n, ty, d)| Some((n, reg::text(ty, &d)?))).collect();
        let mut mine = now.iter().filter(|(_, e)| is(e, b.id));
        if on {
            ok &= reg::set_text(&key, "", &file.to_string_lossy());
            if b.public && mine.next().is_none() {
                // the list is numbered, and the numbers of other programs stay theirs
                let free = (1u32..).map(|n| n.to_string()).find(|n| !now.iter().any(|x| x.0 == *n)).unwrap_or_default();
                ok &= reg::set_text(&list, &free, &format!("{};{}", b.id, b.store));
            }
        } else {
            ok &= mine.all(|(n, _)| reg::delete_value(&list, n)) && reg::delete_value(&key, "") && reg::delete_empty_key(&key);
            let _ = reg::delete_empty_key(&list) && reg::delete_empty_key(b.rules);
        }
    }
    if !on {
        let _ = std::fs::remove_file(&file);
    }
    if ok { Ok(()) } else { Err("the extension for Edge and Chrome could not be set".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_is_told_who_answers() {
        assert_eq!(
            host(Path::new(r"C:\Program Files\topbar\winy-office.exe"), &["abc", "def"]),
            r#"{"name":"id.co.if.n0z0.winy","description":"Winy","path":"C:\\Program Files\\topbar\\winy-office.exe","type":"stdio","allowed_origins":["chrome-extension://abc/","chrome-extension://def/"]}"#
        );
    }

    #[test]
    fn an_entry_is_known_by_the_whole_id() {
        assert!(is("abc;https://x/", "abc") && is("abc", "abc"));
        assert!(!is("abcd;https://x/", "abc") && !is(";https://x/", "") && !is("", ""));
    }
}
