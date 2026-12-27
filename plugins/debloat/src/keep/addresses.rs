//! The addresses to which Windows sends diagnostic data do not resolve on this PC, on whatever network it is, and the programs that
//! send it may not go out. The first is a rule in the DNS client of Windows itself (Name Resolution Policy Table), not in the
//! hosts file: Defender reports Microsoft names there as an attack. Both have fixed names, so undoing needs no journal.
//! A program with a DNS of its own (a browser with secure DNS) does not ask Windows: for those there are the policies in catalog.rs.
use crate::probe::run;
use winy_common::reg;

/// Every name that ends in one of these; without a dot in front only that name.
/// Not here, because something the person needs would stop: Windows Update, Defender and SmartScreen, and
/// settings-win.data.microsoft.com, through which Microsoft also takes back a broken update.
pub(crate) const BLOCKED: &[&str] = &[
    ".events.data.microsoft.com",
    ".events.data.msn.com",
    ".telemetry.microsoft.com",
    ".vortex-win.data.microsoft.com",
    "vortex-win.data.microsoft.com",
    ".vortex.data.microsoft.com",
    "vortex.data.microsoft.com",
];

/// One name of each to try out.
pub(crate) const TRY: &[&str] = &["v10.events.data.microsoft.com", "v20.events.data.microsoft.com", "watson.events.data.microsoft.com", "browser.events.data.msn.com", "watson.telemetry.microsoft.com"];

const RULES: &str = r"HKLM\SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig";
/// Rules of an organization. While there is one, Windows reads no others.
const COMPANY_RULES: &str = r"HKLM\SOFTWARE\Policies\Microsoft\Windows NT\DNSClient\DnsPolicyConfig";
const RULE: &str = "{5d1f2c1e-7a52-4a0b-9d5e-77696e790001}";
const FIREWALL: &str = r"HKLM\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules";

/// (what the rule is called after "Winy: ", what netsh is told)
const OUT: &[(&str, &str)] = &[
    ("DiagTrack", "service=DiagTrack"),
    ("dmwappushservice", "service=dmwappushservice"),
    ("WerSvc", "service=WerSvc"),
    ("CompatTelRunner.exe", r"program=%SystemRoot%\System32\CompatTelRunner.exe"),
    ("DeviceCensus.exe", r"program=%SystemRoot%\System32\DeviceCensus.exe"),
    ("wermgr.exe", r"program=%SystemRoot%\System32\wermgr.exe"),
];

/// Defender for Endpoint, which a company pays for to watch over its PCs, reports through the same addresses and the same service.
pub(crate) fn guarded_by_company() -> bool {
    reg::get_dword(r"HKLM\SOFTWARE\Microsoft\Windows Advanced Threat Protection\Status", "OnboardingState") == Some(1)
}

pub(crate) fn overruled() -> bool {
    !reg::subkeys(COMPANY_RULES).is_empty()
}

fn rule_key() -> String {
    format!(r"{RULES}\{RULE}")
}

/// A REG_MULTI_SZ as it lies in the registry.
pub(crate) fn multi(names: &[&str]) -> Vec<u8> {
    names.iter().flat_map(|n| n.encode_utf16().chain([0])).chain([0]).flat_map(u16::to_le_bytes).collect()
}

pub(crate) fn dns_rule_is_there() -> bool {
    let key = rule_key();
    reg::get_multi(&key, "Name") == BLOCKED && reg::get_text(&key, "GenericDNSServers").as_deref() == Some("0.0.0.0")
}

/// The rules of the firewall that are ours, on, and block.
pub(crate) fn firewall_rules() -> usize {
    let all: Vec<String> = reg::values(FIREWALL).into_iter().filter_map(|(_, ty, data)| reg::text(ty, &data)).collect();
    OUT.iter().filter(|(name, _)| all.iter().any(|r| blocks(r, name))).count()
}

/// `v2.33|Action=Block|Active=TRUE|Dir=Out|...|Name=Winy: DiagTrack|`
pub(crate) fn blocks(rule: &str, name: &str) -> bool {
    let has = |what: &str| rule.split('|').any(|f| f.eq_ignore_ascii_case(what));
    has(&format!("Name=Winy: {name}")) && has("Action=Block") && has("Active=TRUE") && has("Dir=Out")
}

/// Puts up what is missing. Returns the names of what was.
pub(crate) fn block() -> (Vec<String>, u32) {
    if guarded_by_company() {
        unblock();
        return (vec![], 0);
    }
    let (mut new, mut failed) = (vec![], 0);
    if !dns_rule_is_there() {
        const SZ: u32 = 1;
        const MULTI_SZ: u32 = 7;
        let key = rule_key();
        let zero = |s: &str| s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        let ok = reg::set_dword(&key, "Version", 2)
            && reg::set_dword(&key, "ConfigOptions", 8) // only "ask these servers" counts, and at 0.0.0.0 nobody answers
            && reg::set_value(&key, "GenericDNSServers", SZ, &zero("0.0.0.0")).is_ok()
            && reg::set_value(&key, "DisplayName", SZ, &zero("Winy: telemetry of Windows")).is_ok()
            && reg::set_value(&key, "Comment", SZ, &zero("")).is_ok()
            && reg::set_value(&key, "IPSECCARestriction", SZ, &zero("")).is_ok()
            && reg::set_value(&key, "Name", MULTI_SZ, &multi(BLOCKED)).is_ok(); // last: without names the rule does nothing
        failed += !ok as u32;
        let _ = run("ipconfig.exe", &["/flushdns"]);
        new.push("DNS".into());
    }
    if firewall_rules() < OUT.len() {
        let all: Vec<String> = reg::values(FIREWALL).into_iter().filter_map(|(_, ty, data)| reg::text(ty, &data)).collect();
        for (name, what) in OUT.iter().filter(|(name, _)| !all.iter().any(|r| blocks(r, name))) {
            let title = format!("name=Winy: {name}");
            let _ = run("netsh.exe", &["advfirewall", "firewall", "delete", "rule", &title]);
            let ok = run("netsh.exe", &["advfirewall", "firewall", "add", "rule", &title, "dir=out", "action=block", what]).0;
            failed += !ok as u32;
            new.push(format!("firewall {name}"));
        }
    }
    (new, failed)
}

/// False when something of it is still there.
pub(crate) fn unblock() -> bool {
    let key = rule_key();
    if reg::exists(&key, None) {
        for (name, _, _) in reg::values(&key) {
            reg::delete_value(&key, &name);
        }
        reg::delete_empty_key(&key);
        let _ = run("ipconfig.exe", &["/flushdns"]);
    }
    let all: Vec<String> = reg::values(FIREWALL).into_iter().filter_map(|(_, ty, data)| reg::text(ty, &data)).collect();
    for (name, _) in OUT {
        if all.iter().any(|r| r.contains(&format!("|Name=Winy: {name}|"))) {
            let _ = run("netsh.exe", &["advfirewall", "firewall", "delete", "rule", &format!("name=Winy: {name}")]);
        }
    }
    !reg::exists(&key, Some("Name")) && firewall_rules() == 0
}

pub(crate) fn plan() {
    if guarded_by_company() {
        return;
    }
    BLOCKED.iter().for_each(|b| println!("  dns       {b}   -> 0.0.0.0"));
    OUT.iter().for_each(|o| println!("  firewall  {}   -> block", o.0));
}
