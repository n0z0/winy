//! Exclusions that were told and are not there any more.
use super::{Entry, Places, TOLD, readable, risk, taken};
use crate::known;
use std::{collections::{HashMap, HashSet}, time::{Duration, Instant}};

/// What was told and is gone for a while is forgotten, so that its return is told. Not at once: a program that takes one out and
/// writes it again all day long would be told all day long.
#[derive(Default)]
pub struct Gone {
    since: HashMap<String, Instant>,
    /// The first look has been: what is gone by then went away while the PC or the bar was off.
    looked: bool,
}

const AWAY: Duration = Duration::from_secs(60 * 60);

impl Gone {
    /// What to forget of `told`. `now`: the names of the dangerous ones; `kept`: the ones that Winy took out and can put back,
    /// which is no news then.
    fn forget(&mut self, told: &HashSet<String>, now: &[String], kept: &[String], at: Instant) -> Vec<String> {
        let first = !std::mem::replace(&mut self.looked, true);
        self.since.retain(|id, _| told.contains(id));
        let mut out = vec![];
        for id in told.iter().filter(|id| !kept.contains(id)) {
            let old = |since: Option<Instant>| since.is_some_and(|s| at.saturating_duration_since(s) >= AWAY);
            let forget = if now.contains(id) { old(self.since.remove(id)) } else { first || old(Some(*self.since.entry(id.clone()).or_insert(at))) };
            if forget {
                self.since.remove(id);
                out.push(id.clone());
            }
        }
        out
    }

    /// Before asking what is news.
    pub fn look(&mut self, now: &[(String, Entry)]) {
        if !readable() {
            return;
        }
        let (mut told, here) = (known::lines(TOLD), Places::here());
        let now: Vec<String> = now.iter().map(|e| e.0.clone()).collect();
        let kept: Vec<String> = taken().iter().filter_map(|t| risk(t.0, &t.1, &here)).collect();
        let out = self.forget(&told, &now, &kept, Instant::now());
        if !out.is_empty() {
            told.retain(|id| !out.contains(id));
            known::keep(TOLD, &told);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_that_was_away_is_told_again() {
        let (told, t0) = (HashSet::from(["path|c:".to_string(), "process|cmd.exe".into()]), Instant::now());
        let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (all, one) = (ids(&["path|c:", "process|cmd.exe"]), ids(&["process|cmd.exe"]));
        assert_eq!(Gone::default().forget(&told, &one, &[], t0), ids(&["path|c:"]), "gone when the bar starts");
        assert!(Gone::default().forget(&told, &one, &ids(&["path|c:"]), t0).is_empty(), "Winy took it out: putting it back is no news");
        let mut g = Gone::default();
        assert!(g.forget(&told, &all, &[], t0).is_empty());
        assert!(g.forget(&told, &one, &[], t0).is_empty() && g.forget(&told, &all, &[], t0 + AWAY / 2).is_empty(), "away for a moment");
        assert!(g.forget(&told, &one, &[], t0 + AWAY).is_empty());
        assert_eq!(g.forget(&told, &all, &[], t0 + AWAY * 2), ids(&["path|c:"]), "it is back after an hour");
    }
}
