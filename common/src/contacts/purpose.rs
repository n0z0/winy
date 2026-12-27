//! What an address is for, by its name. No Windows call, so it can be tested.
use std::net::IpAddr;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub enum Purpose {
    /// How a program is used, its errors, and advertising: nothing that the person asked for.
    Usage,
    /// No name was asked for: only the program knows where that is.
    Number,
    Other,
    /// Of Microsoft, and none of the known ones.
    Microsoft,
    /// Updates, protection, certificates, the clock, the test for internet.
    Needed,
}

/// The name itself or one below it.
fn under(name: &str, list: &[&str]) -> bool {
    list.iter().any(|d| name.strip_suffix(d).is_some_and(|rest| rest.is_empty() || rest.ends_with('.')))
}

const USAGE: &[&str] = &[
    // Microsoft
    "events.data.microsoft.com", "events.data.msn.com", "telemetry.microsoft.com", "vortex.data.microsoft.com", "vortex-win.data.microsoft.com", "watson.microsoft.com",
    "browser.pipe.aria.microsoft.com", "mobile.pipe.aria.microsoft.com", "applicationinsights.azure.com", "visualstudio.com.akadns.net", "dc.services.visualstudio.com",
    "ads.msn.com", "adsdk.microsoft.com", "adnxs.com", "bat.bing.com", "clarity.ms",
    // makers of programs
    "telemetry.mozilla.org", "crash-reports.mozilla.com", "events.gfe.nvidia.com", "telemetry.gfe.nvidia.com", "telemetry.nvidia.com", "sstats.adobe.com", "cc-api-data.adobe.io", "metrics.apple.com",
    // services that many programs use for this
    "google-analytics.com", "analytics.google.com", "app-measurement.com", "googletagmanager.com", "doubleclick.net", "googlesyndication.com", "googleadservices.com", "crashlytics.com",
    "firebaselogging.googleapis.com", "firebaselogging-pa.googleapis.com", "sentry.io", "bugsnag.com", "amplitude.com", "mixpanel.com", "segment.io", "segment.com", "appsflyer.com",
    "adjust.com", "branch.io", "hotjar.com", "nr-data.net", "newrelic.com", "browser-intake-datadoghq.com", "launchdarkly.com", "posthog.com", "statsigapi.net", "scorecardresearch.com", "criteo.com",
];

const NEEDED: &[&str] = &[
    "windowsupdate.com", "update.microsoft.com", "delivery.mp.microsoft.com", "dsp.mp.microsoft.com", "wdcp.microsoft.com", "wdcpalt.microsoft.com", "wd.microsoft.com",
    "smartscreen.microsoft.com", "smartscreen-prod.microsoft.com", "checkappexec.microsoft.com", "settings-win.data.microsoft.com", "msftconnecttest.com", "msftncsi.com", "time.windows.com",
    "digicert.com", "ocsp.msocsp.com", "oneocsp.microsoft.com", "crl.microsoft.com", "licensing.mp.microsoft.com", "login.live.com", "login.microsoftonline.com",
];

const MICROSOFT: &[&str] = &[
    "microsoft.com", "windows.com", "windows.net", "live.com", "live.net", "msn.com", "bing.com", "bing.net", "office.com", "office.net", "office365.com", "azure.com", "azureedge.net",
    "azurefd.net", "trafficmanager.net", "msedge.net", "microsoftonline.com", "msauth.net", "skype.com", "xboxlive.com", "xboxservices.com", "onedrive.com", "sharepoint.com", "s-microsoft.com",
    "microsoft.net", "microsoftapp.net", "cloud.microsoft", "visualstudio.com", "aka.ms",
];

/// `to`: a name in any case, or empty for an address without one.
pub fn purpose(to: &str) -> Purpose {
    let name = to.trim_end_matches('.').to_ascii_lowercase();
    match name.as_str() {
        "" => Purpose::Number,
        n if under(n, USAGE) => Purpose::Usage,
        n if under(n, NEEDED) => Purpose::Needed,
        n if under(n, MICROSOFT) => Purpose::Microsoft,
        _ => Purpose::Other,
    }
}

/// Programs in which the person says where to go: what they visit is nobody's business, so only usage data and what goes to
/// Microsoft is written down. `file`: lower case.
pub fn chosen_by_person(file: &str) -> bool {
    const NAMES: &[&str] = &[
        "msedge", "msedgewebview2", "chrome", "firefox", "brave", "opera", "vivaldi", "arc", "iexplore", "librewolf", "waterfox", "zen", "tor", "chromium", "thorium", "floorp", "duckduckgo",
        "powershell", "pwsh", "curl", "wget", "ssh", "sftp", "scp", "ftp", "ping", "nslookup", "tracert", "telnet", "mstsc", "git", "git-remote-https", "outlook", "olk", "thunderbird",
    ];
    let name = file.rsplit('\\').next().unwrap_or(file);
    NAMES.contains(&name.trim_end_matches(".exe"))
}

/// A name of the own network, or one that leads nowhere else.
pub fn local_name(name: &str) -> bool {
    let n = name.trim_end_matches('.').to_ascii_lowercase();
    !n.contains('.') || under(&n, &["local", "lan", "home.arpa", "internal", "localdomain", "in-addr.arpa", "ip6.arpa"]) || n.parse::<IpAddr>().is_ok()
}

/// An address of the own network or of this PC.
pub fn local_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local() || a.is_multicast() || a.is_broadcast() || a.is_unspecified(),
        IpAddr::V6(a) => {
            let first = a.segments()[0];
            a.is_loopback() || a.is_unspecified() || a.is_multicast() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_known_with_everything_below_it_and_nothing_beside_it() {
        for (name, is) in [
            ("v10.events.data.microsoft.com", Purpose::Usage), ("Self.Events.Data.Microsoft.com.", Purpose::Usage), ("o123.ingest.sentry.io", Purpose::Usage), ("sentry.io", Purpose::Usage),
            ("settings-win.data.microsoft.com", Purpose::Needed), ("fe2cr.update.microsoft.com", Purpose::Needed), ("graph.microsoft.com", Purpose::Microsoft), ("notmicrosoft.com", Purpose::Other),
            ("mysentry.io", Purpose::Other), ("microsoft.com.evil.example", Purpose::Other), ("", Purpose::Number),
        ] {
            assert_eq!(purpose(name), is, "{name}");
        }
    }

    #[test]
    fn what_a_person_visits_is_left_out() {
        assert!(chosen_by_person(r"c:\program files (x86)\microsoft\edge\application\msedge.exe") && chosen_by_person("curl.exe"));
        assert!(!chosen_by_person(r"c:\windows\system32\svchost.exe") && !chosen_by_person("teams.exe"));
    }

    #[test]
    fn the_own_network_does_not_count() {
        assert!(local_name("printer") && local_name("nas.local") && local_name("1.0.0.10.in-addr.arpa") && local_name("10.0.0.1") && !local_name("a.example.com") && !local_name("mylan.com"));
        for ip in ["10.1.2.3", "192.168.0.9", "127.0.0.1", "224.0.0.167", "169.254.1.1", "::1", "fe80::1", "fd00::1", "ff02::fb", "0.0.0.0"] {
            assert!(local_ip(ip.parse().unwrap()), "{ip}");
        }
        assert!(!local_ip("1.1.1.1".parse().unwrap()) && !local_ip("2606:4700::1111".parse().unwrap()));
    }
}
