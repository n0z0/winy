//! Whose choice is it? A setting of an account that differs from Winy's was changed either by the person, in Settings, or by an
//! upgrade of Windows. What differed before the upgrade was the person's: it stays. No Windows call, so it can be tested.
use std::collections::{BTreeMap, BTreeSet};

/// `key|value` of a setting below HKCU.
pub(crate) type Item = String;

#[derive(Default, Debug, PartialEq, Clone)]
pub(crate) struct Account {
    /// The version of Windows at the last look.
    pub(crate) windows: String,
    pub(crate) own: BTreeSet<Item>,
}

#[derive(Default, Debug, PartialEq)]
pub(crate) struct State {
    /// When everything was last looked at (seconds since 1970), and under which Windows.
    pub(crate) looked: u64,
    pub(crate) windows: String,
    pub(crate) accounts: BTreeMap<String, Account>,
}

impl State {
    pub(crate) fn parse(text: &str) -> State {
        let mut s = State::default();
        for l in text.lines() {
            match l.splitn(3, '|').collect::<Vec<_>>().as_slice() {
                ["looked", t, w] => (s.looked, s.windows) = (t.parse().unwrap_or(0), w.to_string()),
                ["account", sid, w] => s.accounts.entry(sid.to_string()).or_default().windows = w.to_string(),
                ["own", sid, item] => {
                    s.accounts.entry(sid.to_string()).or_default().own.insert(item.to_string());
                }
                _ => {}
            }
        }
        s
    }

    pub(crate) fn text(&self) -> String {
        let mut t = format!("looked|{}|{}\n", self.looked, self.windows);
        for (sid, a) in &self.accounts {
            t += &format!("account|{sid}|{}\n", a.windows);
            a.own.iter().for_each(|i| t += &format!("own|{sid}|{i}\n"));
        }
        t
    }
}

/// `differ`: the settings of this account that are not as Winy wants them, out of `all`. Returns those to set now.
pub(crate) fn decide(known: Option<&Account>, windows: &str, differ: &[Item], all: usize) -> (Vec<Item>, Account) {
    let account = |own: BTreeSet<Item>| Account { windows: windows.into(), own };
    match known {
        // set up by a Winy that kept no list: the few that differ are the person's
        None if differ.len() * 2 <= all => (vec![], account(differ.iter().cloned().collect())),
        None => (differ.to_vec(), account(BTreeSet::new())),
        Some(a) if a.windows == windows => (vec![], account(differ.iter().cloned().collect())),
        Some(a) => (differ.iter().filter(|i| !a.own.contains(*i)).cloned().collect(), account(a.own.clone())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(s: &[&str]) -> Vec<Item> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn a_new_account_gets_everything_and_the_person_may_change_it() {
        let (set, a) = decide(None, "26100", &items(&["a|x", "b|x", "c|x"]), 3);
        assert_eq!((set.len(), a.own.len()), (3, 0));
        let (set, a) = decide(Some(&a), "26100", &items(&["b|x"]), 3);
        assert!(set.is_empty(), "switched on again by the person");
        // the upgrade has switched on a and c as well
        let (set, a) = decide(Some(&a), "26200", &items(&["a|x", "b|x", "c|x"]), 3);
        assert_eq!(set, items(&["a|x", "c|x"]));
        assert_eq!((a.windows.as_str(), a.own.len()), ("26200", 1));
    }

    #[test]
    fn an_account_from_before_the_list_keeps_what_the_person_chose() {
        let (set, a) = decide(None, "26100", &items(&["b|x"]), 20);
        assert!(set.is_empty() && a.own.contains("b|x"));
    }

    #[test]
    fn the_state_survives_a_round_trip_and_damage() {
        let mut s = State { looked: 5, windows: "26200 25H2".into(), ..State::default() };
        s.accounts.insert("S-1-5-21-1".into(), Account { windows: "26200 25H2".into(), own: ["Software\\A|Enabled".to_string()].into() });
        assert_eq!(State::parse(&s.text()), s);
        assert_eq!(State::parse("x\nlooked|no|\n\u{0}|"), State::default());
    }
}
