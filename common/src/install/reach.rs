//! What the updater does when the server of the releases cannot be reached: another try, then the copy on Winy's site.
use super::RELEASE_BASE;

/// A copy of the newest release on Winy's site (.github/workflows/site.yml). GitHub's release servers have only IPv4 addresses, the
/// site has IPv6 too. It is asked only when the first cannot be reached, and what it sends is checked in the same way.
const RELEASE_COPY: &str = "https://n0z0.if.co.id/winy/release";

/// Where the copy of a file of the release lies.
pub fn release_copy(url: &str) -> Option<String> {
    let name = url.strip_prefix(RELEASE_BASE)?.rsplit('/').next()?;
    ["manifest.txt", "manifest.sig", "Winy.exe"].contains(&name).then(|| format!("{RELEASE_COPY}/{name}"))
}

/// Exit codes of curl that say that the server was not reached: those of `curl_try_again`, and too long a wait.
pub fn curl_unreachable(exit: Option<i32>) -> bool {
    exit == Some(28) || curl_try_again(exit)
}

/// Exit codes of curl after which another try can work: no answer from the DNS, no connection, or one that broke off. Its own
/// `--retry` leaves these out, and the option that adds them is unknown to the curl.exe of older Windows.
pub fn curl_try_again(exit: Option<i32>) -> bool {
    matches!(exit, Some(6 | 7 | 18 | 35 | 52 | 56))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_is_asked_for_the_files_of_a_release_when_there_is_no_connection() {
        assert_eq!(release_copy(&format!("{RELEASE_BASE}/latest/download/manifest.txt")).as_deref(), Some("https://n0z0.if.co.id/winy/release/manifest.txt"));
        assert_eq!(release_copy(&format!("{RELEASE_BASE}/download/v1.2.3/Winy.exe")).as_deref(), Some("https://n0z0.if.co.id/winy/release/Winy.exe"));
        assert!(release_copy(&format!("{RELEASE_BASE}/download/v1.2.3/other.exe")).is_none() && release_copy("https://example.com/Winy.exe").is_none());
        assert!(curl_unreachable(Some(28)) && curl_unreachable(Some(7)) && !curl_unreachable(Some(0)) && !curl_unreachable(Some(60)), "a wrong certificate is no missing connection");
        assert!(curl_try_again(Some(7)) && curl_try_again(Some(35)), "a connection that broke off");
        assert!(!curl_try_again(Some(0)) && !curl_try_again(Some(22)) && !curl_try_again(Some(28)) && !curl_try_again(None));
    }
}
