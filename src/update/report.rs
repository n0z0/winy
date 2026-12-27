//! The text of `audit --json` and the one word for how updates stand. No Windows call, so it can be tested.
use winy_common::json::text;

pub struct Program {
    pub program: String,
    pub component: &'static str,
    pub pid: u32,
    pub session: u32,
    pub started: Option<u64>,
    /// None: from before Winy kept a list.
    pub version: Option<String>,
    pub old: bool,
}

pub struct Facts {
    pub now: u64,
    pub installed: Option<String>,
    pub latest: Option<String>,
    pub newer: bool,
    pub required: bool,
    pub automatic: bool,
    pub asks_first: bool,
    pub switched_off_by_hand: bool,
    /// The hourly task: None = it is missing.
    pub task: Option<bool>,
    pub last_check: Option<u64>,
    pub last_ok: Option<u64>,
    pub failures: u32,
    pub note: String,
    pub critical: Option<(String, u64)>,
    pub running: Vec<Program>,
    /// What debloat.exe says about Windows itself, as JSON.
    pub windows: Option<String>,
}

/// A PC that is on every day has checked within this time.
const SILENT: u64 = 3 * 24 * 3600;

pub fn status(f: &Facts) -> &'static str {
    if f.installed.is_none() {
        "not_installed"
    } else if !f.automatic {
        "off"
    } else if f.task != Some(true) {
        "blocked"
    } else if f.failures >= 3 {
        "failing"
    } else if f.newer {
        if f.asks_first { "waiting_for_person" } else { "pending" }
    } else if f.running.iter().any(|p| p.old) {
        "restart_needed"
    } else if f.last_ok.is_none_or(|t| f.now.saturating_sub(t) > SILENT) {
        "not_checked_lately"
    } else {
        "up_to_date"
    }
}

/// 2026-12-27T09:05:00Z (civil_from_days of Howard Hinnant).
pub fn iso(t: u64) -> String {
    let z = (t / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", t / 3600 % 24, t / 60 % 60, t % 60)
}

fn maybe(v: Option<&str>) -> String {
    v.map_or("null".into(), text)
}

fn time(v: Option<u64>) -> String {
    v.map_or("null".into(), |t| text(&iso(t)))
}

pub fn json(f: &Facts) -> String {
    let task = match f.task {
        Some(true) => "on",
        Some(false) => "off",
        None => "missing",
    };
    let critical = f.critical.as_ref().map_or("null".into(), |(v, due)| format!("{{\"replaces_older_than\": {}, \"restart_after\": {}}}", text(v), text(&iso(*due))));
    let running: Vec<String> = f.running.iter().map(|p| format!(
        "\n    {{\"program\": {}, \"component\": {}, \"pid\": {}, \"session\": {}, \"started\": {}, \"version\": {}, \"old_version\": {}}}",
        text(&p.program), text(p.component), p.pid, p.session, time(p.started), maybe(p.version.as_deref()), p.old
    )).collect();
    format!(
        "{{\n  \"schema\": 1,\n  \"time\": {},\n  \"installed\": {},\n  \"latest_known\": {},\n  \"updates\": {{\n    \"status\": {},\n    \"required_by_policy\": {},\n    \"automatic\": {},\n    \"asks_first\": {},\n    \"switched_off_by_hand\": {},\n    \"task\": {},\n    \"last_check\": {},\n    \"last_check_that_worked\": {},\n    \"failures_in_a_row\": {},\n    \"last_answer\": {}\n  }},\n  \"critical\": {critical},\n  \"running\": [{}{}],\n  \"windows\": {}\n}}",
        text(&iso(f.now)), maybe(f.installed.as_deref()), maybe(f.latest.as_deref()), text(status(f)), f.required, f.automatic, f.asks_first,
        f.switched_off_by_hand, text(task), time(f.last_check), time(f.last_ok), f.failures, text(&f.note), running.join(","), if running.is_empty() { "" } else { "\n  " },
        f.windows.as_deref().unwrap_or("null")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            now: 1_798_362_300, installed: Some("v0.8.33".into()), latest: None, newer: false, required: false, automatic: true, asks_first: false,
            switched_off_by_hand: false, task: Some(true), last_check: Some(1_798_362_000), last_ok: Some(1_798_362_000), failures: 0, note: "Up to date".into(),
            critical: None, running: vec![], windows: None,
        }
    }

    #[test]
    fn whatever_holds_updates_back_shows() {
        let old = || Program { program: "topbar.exe".into(), component: "topbar", pid: 5, session: 1, started: Some(1), version: None, old: true };
        assert_eq!(status(&facts()), "up_to_date");
        assert_eq!(status(&Facts { automatic: false, ..facts() }), "off");
        assert_eq!(status(&Facts { task: Some(false), ..facts() }), "blocked");
        assert_eq!(status(&Facts { task: None, ..facts() }), "blocked");
        assert_eq!(status(&Facts { failures: 3, ..facts() }), "failing");
        assert_eq!(status(&Facts { newer: true, ..facts() }), "pending");
        assert_eq!(status(&Facts { newer: true, asks_first: true, ..facts() }), "waiting_for_person");
        assert_eq!(status(&Facts { running: vec![old()], ..facts() }), "restart_needed");
        assert_eq!(status(&Facts { last_ok: Some(1_798_362_300 - 4 * 86_400), ..facts() }), "not_checked_lately");
        assert_eq!(status(&Facts { last_ok: None, ..facts() }), "not_checked_lately");
        assert_eq!(status(&Facts { installed: None, ..facts() }), "not_installed");
    }

    #[test]
    fn times_are_written_as_iso_8601() {
        assert_eq!([0, 951_782_399, 951_782_400, 1_798_362_300].map(iso), ["1970-01-01T00:00:00Z", "2000-02-28T23:59:59Z", "2000-02-29T00:00:00Z", "2026-12-27T09:05:00Z"]);
    }

    #[test]
    fn the_json_is_whole_and_escaped() {
        let p = Program { program: "wintools.exe".into(), component: "wintools", pid: 7, session: 2, started: None, version: Some("v0.8.30".into()), old: true };
        let j = json(&Facts { note: "a \"b\" C:\\x\n".into(), critical: Some(("v0.8.33".into(), 0)), running: vec![p], windows: Some("{\"edition\": \"Core\"}".into()), ..facts() });
        assert!(j.contains(r#""last_answer": "a \"b\" C:\\x\u000a""#), "{j}");
        assert!(j.contains(r#""critical": {"replaces_older_than": "v0.8.33", "restart_after": "1970-01-01T00:00:00Z"}"#));
        assert!(j.contains(r#""started": null, "version": "v0.8.30", "old_version": true"#));
        assert!(j.contains(r#""windows": {"edition": "Core"}"#) && json(&facts()).contains(r#""windows": null"#));
        assert_eq!((j.matches('{').count(), j.matches('[').count()), (j.matches('}').count(), j.matches(']').count()));
    }
}
