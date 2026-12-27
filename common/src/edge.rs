//! Microsoft Edge: whether it is here, and whether this PC can do without it. `Winy.exe edge off` removes it (`install::edge`); the part that
//! other programs show their pages with (WebView2) is a program of its own and stays.
use crate::reg;
use std::path::PathBuf;

/// What Winy changed, so that it can be put back. There while Edge is kept away.
pub const STATE: &str = r"HKLM\SOFTWARE\Winy\edge";

/// Why it has to stay for now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// The only browser of this PC.
    Alone,
    /// Links open in it.
    Default,
}

fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramFiles(x86)").unwrap_or_else(|| r"C:\Program Files (x86)".into())).join(r"Microsoft\Edge\Application")
}

pub fn here() -> bool {
    folder().join("msedge.exe").is_file()
}

/// Its own installer, the newest one.
pub fn setup() -> Option<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder()).ok()?.flatten().map(|e| e.path().join(r"Installer\setup.exe")).filter(|p| p.is_file()).collect();
    all.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
    all.pop()
}

/// Winy removed it and keeps it from coming back.
pub fn away() -> bool {
    reg::exists(STATE, None)
}

/// `"C:\x\chrome.exe" -- "%1"` -> the program.
fn program(command: &str) -> &str {
    let c = command.trim();
    match c.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or(rest),
        None => c.to_ascii_lowercase().find(".exe").map_or(c, |i| &c[..i + 4]),
    }
}

fn is_another(key: &str) -> bool {
    !key.eq_ignore_ascii_case("IEXPLORE.EXE") && !key.to_ascii_lowercase().starts_with("microsoft edge")
}

/// Whether another browser is installed: a program that is there, not only its entry.
pub fn another() -> bool {
    ["HKLM", "HKCU"].iter().map(|root| format!(r"{root}\SOFTWARE\Clients\StartMenuInternet")).any(|key| {
        reg::subkeys(&key).iter().filter(|b| is_another(b)).any(|b| reg::get_text(&format!(r"{key}\{b}\shell\open\command"), "").is_some_and(|c| std::path::Path::new(program(&c)).is_file()))
    })
}

fn opens_links(choice: Option<&str>) -> bool {
    // no choice at all: Windows opens them in Edge
    choice.is_none_or(|p| p.to_ascii_lowercase().starts_with("msedge"))
}

/// What has to be done first by the person who asks.
pub fn hold() -> Option<Hold> {
    if !another() {
        return Some(Hold::Alone);
    }
    let one = |scheme: &str| {
        let base = format!(r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{scheme}");
        reg::get_text(&format!(r"{base}\UserChoiceLatest\ProgId"), "ProgId").or_else(|| reg::get_text(&format!(r"{base}\UserChoice"), "ProgId"))
    };
    ["https", "http"].iter().any(|s| opens_links(one(s).as_deref())).then_some(Hold::Default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_of_a_browser_is_found() {
        assert_eq!(program(r#""C:\Program Files\Mozilla Firefox\firefox.exe" -url "%1""#), r"C:\Program Files\Mozilla Firefox\firefox.exe");
        assert_eq!(program(r"C:\Program Files\X\x.EXE --y"), r"C:\Program Files\X\x.EXE");
        assert_eq!(program(""), "");
    }

    #[test]
    fn edge_and_internet_explorer_are_no_other_browser() {
        assert!(is_another("Google Chrome") && is_another("Firefox-308046B0AF4A39CB"));
        assert!(!is_another("Microsoft Edge") && !is_another("iexplore.exe") && !is_another("Microsoft Edge Beta"));
    }

    #[test]
    fn links_open_in_edge_until_something_else_is_chosen() {
        assert!(opens_links(None) && opens_links(Some("MSEdgeHTM")));
        assert!(!opens_links(Some("ChromeHTML")) && !opens_links(Some("FirefoxURL-308046B0AF4A39CB")));
    }
}
