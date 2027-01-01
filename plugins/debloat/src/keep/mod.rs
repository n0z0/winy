//! `debloat --keep`, started every hour by the update task (as SYSTEM): what Winy switched off stays off. Windows switches some of it
//! on again, above all with an upgrade. Once a day, and at once under a new version of Windows, everything that sends data is
//! looked at; settings of an account that the person can reach in Settings only after an upgrade (own.rs). Says what it did in
//! lines that begin with `@`, for the event log.
pub(crate) mod accounts;
pub(crate) mod addresses;
pub(crate) mod audit;
pub(crate) mod own;
pub(crate) mod samples;

use crate::{
    apply::{Log, prepare},
    catalog::{Group, REPORT_TASKS, regs, services},
    probe::{Val, data_dir, reg_set, reg_val, run, start_mode, task_enabled, tasks, undo_path},
};
use own::State;
use std::fs;
use winy_common::{reg, tweaks::TELEMETRY_TASKS};

const DAY: u64 = 24 * 3600;

/// Services that send something or watch the screen. The others in the list only take memory: whoever starts one again needs it.
const SENDING: &[&str] = &["DiagTrack", "dmwappushservice", "WerSvc", "whesvc", "WSAIFabricSvc"];

/// Set for speed, not for privacy.
const NOT_PRIVACY: &[&str] = &["AllowGameDVR", "StartupBoostEnabled", "BackgroundModeEnabled"];

/// `26200 25H2`: changes with an upgrade, not with the updates of every month.
pub(crate) fn windows() -> String {
    const NT: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    format!("{} {}", reg::get_text(NT, "CurrentBuildNumber").unwrap_or_default(), reg::get_text(NT, "DisplayVersion").unwrap_or_default())
}

pub(crate) fn sending() -> Vec<&'static str> {
    // Defender for Endpoint reports through DiagTrack
    services().into_iter().map(|s| s.0).filter(|s| SENDING.contains(s) && !(*s == "DiagTrack" && addresses::guarded_by_company())).collect()
}

pub(crate) fn machine_regs() -> Vec<(&'static str, &'static str, u32)> {
    regs().into_iter().filter(|r| r.0.starts_with("HKLM") && !NOT_PRIVACY.contains(&r.1)).map(|r| (r.0, r.1, r.2)).collect()
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn state_file() -> std::path::PathBuf {
    data_dir().join("state.txt")
}

/// The accounts and the addresses, also right after `--apply`. Returns the number of failures.
pub(crate) fn beyond_base() -> Result<u32, String> {
    let (mut state, windows) = (State::parse(&fs::read_to_string(state_file()).unwrap_or_default()), windows());
    let (new, mut failed) = addresses::block();
    new.iter().for_each(|n| println!("@blocked {n}"));
    let mut log: Option<Log> = None;
    let (touched, f) = accounts::everyone(&mut state, &windows, &mut |line| {
        if log.is_none() {
            log = Log::open(&accounts::journal()).ok();
        }
        log.as_mut().is_some_and(|l| l.line(line).is_ok())
    });
    failed += f;
    if touched > 0 {
        println!("@accounts {touched}");
    }
    fs::write(state_file(), state.text()).map_err(|e| e.to_string())?;
    Ok(failed)
}

/// Looks at everything for the whole PC that sends data. Returns what had been switched on again.
fn machine() -> Result<Vec<String>, String> {
    let path = undo_path(Group::Base);
    let known = fs::read_to_string(&path).unwrap_or_default();
    let mut log = Log::open(&path)?;
    let mut again = vec![];
    // the first entry of a setting holds what was there before Winy: later ones would only make the file longer
    let mut note = |entry: &str, old: &str| known.lines().any(|l| l.starts_with(entry)) || log.line(&format!("{entry}{old}")).is_ok();
    for svc in sending() {
        let Some(mode) = start_mode(svc).filter(|m| *m != "disabled") else { continue };
        if note(&format!("svc|{svc}|"), mode) && winy_common::svc::set_start(svc, "disabled") {
            winy_common::svc::stop(svc);
            again.push(svc.to_string());
        }
    }
    for (key, value, data) in machine_regs() {
        let old = match reg_val(key, value) {
            Val::Dword(d) if d == data => continue,
            Val::Other => continue,
            Val::Dword(d) => d.to_string(),
            Val::Missing => "-".into(),
        };
        if note(&format!("reg|{key}|{value}|"), &old) && reg_set(key, value, data) {
            again.push(value.to_string());
        }
    }
    for t in tasks(&[TELEMETRY_TASKS, REPORT_TASKS].concat()) {
        if task_enabled(&t) == Some(true) && note(&format!("task|{t}"), "") && run("schtasks.exe", &["/change", "/tn", &t, "/disable"]).0 {
            again.push(t);
        }
    }
    Ok(again)
}

pub(crate) fn keep() -> Result<(), String> {
    prepare(&data_dir())?; // before anything in there is read: this runs as SYSTEM
    // before the first --apply, or after --undo, there is nothing to keep
    if !undo_path(Group::Base).is_file() {
        if !samples::wanted() {
            samples::undo();
        }
        return Ok(());
    }
    match samples::follow_policy() {
        Some(true) => println!("@samples off"),
        Some(false) => println!("@samples as before"),
        None => {}
    }
    let state = State::parse(&fs::read_to_string(state_file()).unwrap_or_default());
    let (windows, now) = (windows(), now());
    if state.windows != windows || now.abs_diff(state.looked) >= DAY {
        let again = machine()?;
        if !again.is_empty() {
            println!("@again {}", again.join(", "));
        }
        fs::write(state_file(), State { looked: now, windows, ..state }.text()).map_err(|e| e.to_string())?;
    }
    beyond_base().map(|_| ())
}

pub(crate) fn undo() -> Result<(), String> {
    let gone = addresses::unblock();
    samples::undo();
    accounts::undo()?;
    let _ = fs::remove_file(state_file());
    if gone { Ok(()) } else { Err("DNS, firewall".into()) }
}
