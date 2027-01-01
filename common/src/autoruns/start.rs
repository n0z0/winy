//! How a task starts: how often, and with which rights. Pure; the texts are for the bar and for Settings.
use super::tasks::tags;
use crate::{t, tf};

/// Empty for everything that is no task: nothing is claimed about that.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Start {
    /// It repeats every so many minutes; 0: it does not.
    pub every: u32,
    /// With the highest run level, or as the system account.
    pub admin: bool,
}

const TRIGGERS: [&str; 8] = ["TimeTrigger", "CalendarTrigger", "LogonTrigger", "BootTrigger", "RegistrationTrigger", "EventTrigger", "IdleTrigger", "SessionStateChangeTrigger"];

/// `PT3M`, `PT1H30M`, `P1D` in minutes, at least 1.
fn minutes(s: &str) -> Option<u32> {
    let s = s.trim().strip_prefix('P')?;
    let (date, time) = s.split_once('T').unwrap_or((s, ""));
    let mut seconds = 0u64;
    for (part, units) in [(date, &[('D', 86_400u64)][..]), (time, &[('H', 3_600), ('M', 60), ('S', 1)][..])] {
        let mut number = String::new();
        for c in part.chars() {
            if c.is_ascii_digit() {
                number.push(c);
                continue;
            }
            let n = u64::from(std::mem::take(&mut number).parse::<u32>().ok()?);
            match units.iter().find(|u| u.0 == c) {
                Some(u) => seconds += n * u.1,
                None if n == 0 => {} // P0Y0M0DT0H3M0S
                None => return None,
            }
        }
        if !number.is_empty() {
            return None;
        }
    }
    (seconds > 0).then(|| (seconds / 60).clamp(1, 44_640) as u32) // Windows allows up to 31 days
}

impl Start {
    /// From a task's XML. A trigger that is switched off does not count.
    pub(super) fn read(xml: &str) -> Start {
        let first = |x: &str, t: &str| tags(x, t).first().map_or(String::new(), |s| s.trim().to_string());
        let every = TRIGGERS.iter().flat_map(|t| tags(xml, t)).filter(|t| first(t, "Enabled") != "false").filter_map(|t| minutes(&first(t, "Interval"))).min().unwrap_or(0);
        let who = first(xml, "Principals"); // a sign-in trigger has a UserId too
        let system = ["S-1-5-18", "SYSTEM", r"NT AUTHORITY\SYSTEM"].iter().any(|s| first(&who, "UserId").eq_ignore_ascii_case(s));
        Start { every, admin: system || first(&who, "RunLevel") == "HighestAvailable" }
    }

    /// For a notice: `Timed 3 admin`.
    pub(super) fn code(self, source: &str) -> String {
        let every = if self.every > 0 { format!(" {}", self.every) } else { String::new() };
        format!("{source}{every}{}", if self.admin { " admin" } else { "" })
    }

    /// Back from that: the name of the source and the rest.
    pub fn of_code(code: &str) -> (&str, Start) {
        let (source, rest) = code.split_once(' ').unwrap_or((code, ""));
        let mut s = Start::default();
        for w in rest.split(' ') {
            match w {
                "admin" => s.admin = true,
                w => s.every = w.parse().unwrap_or(s.every),
            }
        }
        (source, s)
    }

    /// "Runs every 3 min, with administrator rights"; empty when there is nothing to say.
    pub fn text(self) -> String {
        let every = match self.every {
            0 => String::new(),
            n if n % 60 == 0 => {
                let n = n / 60;
                tf!("каждые {n} ч", "every {n} h", ja: "{n} 時間ごと", pt: "a cada {n} h", zh: "每 {n} 小时", es: "cada {n} h", de: "alle {n} Std.", fr: "toutes les {n} h", tr: "{n} saatte bir", tw: "每 {n} 小時", ko: "{n}시간마다", uk: "кожні {n} год", id: "setiap {n} jam")
            }
            n => tf!("каждые {n} мин", "every {n} min", ja: "{n} 分ごと", pt: "a cada {n} min", zh: "每 {n} 分钟", es: "cada {n} min", de: "alle {n} Min.", fr: "toutes les {n} min", tr: "{n} dakikada bir", tw: "每 {n} 分鐘", ko: "{n}분마다", uk: "кожні {n} хв", id: "setiap {n} menit"),
        };
        let rights = if self.admin {
            t!("с правами администратора", "with administrator rights", ja: "管理者権限で", pt: "com direitos de administrador", zh: "以管理员权限", es: "con permisos de administrador", de: "mit Administratorrechten", fr: "avec des droits d’administrateur", tr: "yönetici haklarıyla", tw: "以系統管理員權限", ko: "관리자 권한으로", uk: "з правами адміністратора", id: "dengan hak administrator")
        } else {
            ""
        };
        let all = [every.as_str(), rights].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        if all.is_empty() {
            return all;
        }
        tf!("Запускается {all}", "Runs {all}", ja: "実行: {all}", pt: "Executa {all}", zh: "运行：{all}", es: "Se ejecuta {all}", de: "Läuft {all}", fr: "S’exécute {all}", tr: "Çalışma: {all}", tw: "執行：{all}", ko: "실행: {all}", uk: "Запускається {all}", id: "Berjalan {all}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intervals_read_as_minutes() {
        for (s, want) in [("PT3M", 3), ("PT1H30M", 90), ("P1D", 1440), ("P0Y0M0DT0H3M0S", 3), ("PT30S", 1), (" PT5M\n", 5), ("P31D", 44_640)] {
            assert_eq!(minutes(s), Some(want), "{s}");
        }
        for s in ["", "3", "P", "PT", "PT3", "P1M", "P1Y", "PTM", "PT99999999999M", "PT0M"] {
            assert_eq!(minutes(s), None, "{s}");
        }
    }

    #[test]
    fn a_task_says_how_often_and_with_which_rights() {
        let xml = |level: &str, user: &str| format!(r#"<Task><Triggers><TimeTrigger><Repetition><Interval>PT3M</Interval></Repetition><Enabled>true</Enabled></TimeTrigger><TimeTrigger><Repetition><Interval>PT1M</Interval></Repetition><Enabled>false</Enabled></TimeTrigger><LogonTrigger><UserId>S-1-5-18</UserId></LogonTrigger></Triggers><Principals><Principal id="a"><UserId>{user}</UserId><RunLevel>{level}</RunLevel></Principal></Principals><Settings><RestartOnFailure><Interval>PT1M</Interval></RestartOnFailure></Settings></Task>"#);
        assert_eq!(Start::read(&xml("HighestAvailable", "S-1-5-21-1")), Start { every: 3, admin: true });
        assert_eq!(Start::read(&xml("LeastPrivilege", "S-1-5-21-1")), Start { every: 3, admin: false }, "the sign-in of the system account is a trigger, not the rights");
        assert!(Start::read(&xml("LeastPrivilege", "S-1-5-18")).admin);
        assert_eq!(Start::read("<Task/>"), Start::default());
    }

    #[test]
    fn a_notice_keeps_it() {
        for s in [Start::default(), Start { every: 3, admin: true }, Start { every: 90, admin: false }, Start { every: 0, admin: true }] {
            assert_eq!(Start::of_code(&s.code("Timed")), ("Timed", s));
        }
        assert_eq!(Start { every: 3, admin: true }.code("Timed"), "Timed 3 admin");
        assert_eq!(Start::of_code("Run"), ("Run", Start::default()), "as older versions wrote it");
        assert_eq!(Start::default().text(), "");
        let t = Start { every: 120, admin: true }.text();
        assert!(t.contains("2 ч") && t.contains(", "), "{t}");
    }
}
