//! `debloat --audit`: how Windows stands on this PC, as the part "windows" of `Winy.exe audit --json`. Reads only, and says plainly
//! what Winy cannot switch off.
use super::{accounts, addresses, machine_regs, own::State, samples, sending, state_file, windows};
use crate::{
    catalog::{Group, REPORT_TASKS},
    probe::{Val, reg_val, start_mode, task_enabled, tasks, undo_path},
};
use std::{fs, net::ToSocketAddrs};
use winy_common::{json::text, reg, tweaks::TELEMETRY_TASKS};

/// What still reaches Microsoft, whatever Winy does. Names as Microsoft lists them for Windows 11.
const STILL: &[(&str, &str, &str)] = &[
    ("Windows Update", "*.windowsupdate.com, *.update.microsoft.com, *.delivery.mp.microsoft.com", "security updates; left on"),
    ("Microsoft Defender", "wdcp.microsoft.com, wdcpalt.microsoft.com", "protection from the cloud, and suspicious files unless samples are off; left on"),
    ("SmartScreen", "*.smartscreen.microsoft.com, *.smartscreen-prod.microsoft.com, checkappexec.microsoft.com", "checks downloads and sites; left on"),
    ("Windows configuration", "settings-win.data.microsoft.com", "also how Microsoft takes back a broken update; left on"),
    ("Certificates", "ctldl.windowsupdate.com", "lists of trusted and revoked certificates; left on"),
    ("Connection test", "www.msftconnecttest.com", "whether there is internet; left on"),
    ("Time", "time.windows.com", "sets the clock; left on"),
    ("Activation and Store licences", "licensing.mp.microsoft.com", "left on"),
    ("Microsoft account, if one is used", "login.live.com", "left on"),
    ("Store, OneDrive, Teams, Office, Edge and other Microsoft programs that are installed", "", "for what they do; remove those you do not use"),
    ("Programs with a DNS of their own", "", "a browser with secure DNS does not ask Windows for addresses, so the block below does not reach it"),
];

/// `EditionID`: only these do what "send nothing" asks for.
pub(crate) fn can_send_nothing(edition: &str) -> bool {
    ["Enterprise", "Education", "IoTEnterprise", "Server"].iter().any(|e| edition.starts_with(e))
}

fn list(items: &[String]) -> String {
    format!("[{}]", items.iter().map(|i| text(i)).collect::<Vec<_>>().join(", "))
}

fn account(sid: &str, state: &State) -> String {
    let folder = accounts::profile(sid).and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
    let open = reg::exists(&format!(r"HKU\{sid}"), None);
    let differ = if open { list(&accounts::differ(&format!(r"HKU\{sid}"))) } else { "null".into() };
    let version = state.accounts.get(sid).map_or("null".into(), |a| text(&a.windows));
    format!("{{\"sid\": {}, \"folder\": {}, \"signed_in\": {open}, \"set_under_windows\": {version}, \"different\": {differ}}}", text(sid), text(&folder))
}

pub(crate) fn json() -> String {
    const NT: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let edition = reg::get_text(NT, "EditionID").unwrap_or_default();
    let state = State::parse(&fs::read_to_string(state_file()).unwrap_or_default());
    let level = if can_send_nothing(&edition) {
        "off"
    } else {
        "reduced: in this edition Microsoft offers no setting that stops the data it calls required. That is a limit of Windows, not a mistake on this PC"
    };
    let on: Vec<String> = sending().into_iter().filter(|s| start_mode(s).is_some_and(|m| m != "disabled")).map(String::from)
        .chain(machine_regs().into_iter().filter(|(k, v, d)| reg_val(k, v) != Val::Dword(*d)).map(|(_, v, _)| v.to_string()))
        .chain(tasks(&[TELEMETRY_TASKS, REPORT_TASKS].concat()).into_iter().filter(|t| task_enabled(t) == Some(true)))
        .collect();
    let still: Vec<String> = STILL.iter().map(|(what, where_, why)| format!("\n      {{\"what\": {}, \"addresses\": {}, \"note\": {}}}", text(what), text(where_), text(why))).collect();
    let people: Vec<String> = accounts::everybody().iter().map(|s| format!("\n      {}", account(s, &state))).collect();
    let tried: Vec<String> = addresses::TRY.iter().map(|n| format!("{}: {}", text(n), (*n, 443).to_socket_addrs().is_ok_and(|mut a| a.next().is_some()))).collect();
    format!(
        "{{\n    \"edition\": {}, \"version\": {},\n    \"privacy_component\": {},\n    \"diagnostic_data\": {},\n    \"switched_on_again\": {},\n    \"new_accounts_covered\": {},\n    \"accounts\": [{}],\n    \"blocked\": {{\n      \"dns_rule\": {}, \"firewall_rules\": {}, \"left_off_for_defender_for_endpoint\": {}, \"overruled_by_company_dns_policy\": {},\n      \"addresses\": {},\n      \"still_resolve\": {{{}}}\n    }},\n    \"defender_samples\": {},\n    \"still_connects\": [{}]\n  }}",
        text(&edition), text(&windows()), undo_path(Group::Base).is_file(), text(level), list(&on), state.accounts.contains_key(accounts::TEMPLATE), people.join(","),
        addresses::dns_rule_is_there(), addresses::firewall_rules(), addresses::guarded_by_company(), addresses::overruled(),
        list(&addresses::BLOCKED.iter().map(|b| b.to_string()).collect::<Vec<_>>()), tried.join(", "),
        text(if samples::off() { "off, by policy" } else { "as Defender is set" }), still.join(",")
    )
}
