//! A task that was switched off in Settings and is on again: what it belongs to does that, or a person. It is told once more, though
//! the task itself is known.
use super::*;
use winy_common::{autoruns::{Source, State, switched_off, task_state}, known};

/// One line for each time it was switched off: the task and when.
const TOLD: &str = "autoruns-back.txt";
/// Settings writes down the task first and switches it off then.
const AGAIN: Duration = Duration::from_secs(3);

/// The entries of tasks that are on although they were switched off, with the line to remember.
fn hits<'a>(now: &'a [Entry], off: &[(String, String)]) -> Vec<(String, &'a Entry)> {
    let when = |e: &Entry| off.iter().find(|o| o.0.eq_ignore_ascii_case(&e.name)).map(|o| format!("{}|{}", o.0.to_lowercase(), o.1));
    now.iter().filter(|e| matches!(e.source, Source::Task | Source::Timed)).filter_map(|e| Some((when(e)?, e))).collect()
}

pub(super) fn look(now: &[Entry]) -> Vec<Entry> {
    let told = known::lines(TOLD);
    let found = |off: &[(String, String)]| hits(now, off).into_iter().filter(|h| !told.contains(&h.0)).collect::<Vec<_>>();
    if !autoruns::warn_on() || found(&switched_off()).is_empty() {
        return vec![];
    }
    std::thread::sleep(AGAIN);
    let list: Vec<(String, &Entry)> = found(&switched_off()).into_iter().filter(|h| task_state(&h.1.name) == State::On).collect();
    let ids: Vec<String> = list.iter().map(|h| h.0.clone()).collect();
    known::untold(TOLD, &ids).into_iter().map(|i| list[i].1.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_task_that_was_switched_off_is_back() {
        let e = |source, name: &str| Entry { source, name: name.into(), command: "a".into(), file: String::new(), last: String::new(), start: Default::default() };
        let now = [e(Source::Timed, r"\Up"), e(Source::Timed, r"\Other"), e(Source::Run, r"\Up")];
        let got = hits(&now, &[(r"\UP".into(), "5".into()), (r"\gone".into(), "6".into())]);
        assert_eq!(got.iter().map(|h| (h.0.as_str(), h.1.name.as_str(), h.1.source)).collect::<Vec<_>>(), [(r"\up|5", r"\Up", Source::Timed)]);
        assert!(hits(&now, &[]).is_empty());
    }
}
