//! Which files a job uses. Jobs run side by side; two that use the same files go one after the other.
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}};

type Paths = HashSet<PathBuf>;

/// `reads`: has to stay as it is (what is copied or packed). `takes`: goes away. `makes`: these names come. `fills`: folders that get
/// new things whose names are not known yet (an archive unpacked into them).
#[derive(Default)]
pub struct Touches { reads: Paths, takes: Paths, makes: Paths, fills: Paths }

impl Touches {
    pub fn delete(what: &[PathBuf]) -> Touches { Touches { takes: real(what), ..Touches::default() } }

    pub fn make(from: &[PathBuf], makes: &[PathBuf]) -> Touches { Touches { reads: real(from), makes: real(makes), ..Touches::default() } }

    pub fn fill(from: &[PathBuf], folders: &[PathBuf]) -> Touches { Touches { reads: real(from), fills: real(folders), ..Touches::default() } }

    /// Two pastes that make the same name take turns: the second finds the name taken.
    pub fn paste(from: &[PathBuf], to: &Path, cut: bool) -> Touches {
        let makes: Vec<PathBuf> = from.iter().filter_map(|p| p.file_name()).map(|n| to.join(n)).collect();
        if cut { Touches { makes: real(&makes), ..Touches::delete(from) } } else { Touches::make(from, &makes) }
    }

    /// One of the two changes what the other uses.
    pub fn meets(&self, other: &Touches) -> bool { self.disturbs(other) || other.disturbs(self) }

    fn disturbs(&self, o: &Touches) -> bool {
        [&o.reads, &o.takes, &o.makes].into_iter().any(|p| related(&self.takes, p))
            || related(&self.makes, &o.makes) || related(&self.makes, &o.reads)
            // something else in the folder may be read or go away meanwhile, the folder itself not
            || related(&self.fills, &o.makes) || related(&self.fills, &o.fills) || within(&self.fills, &o.reads) || within(&self.fills, &o.takes)
    }

    /// What `dir` shows changes: something directly in it, or `dir` lies in what does.
    pub fn changes(&self, dir: &Path) -> bool {
        let shown = real(&[dir.to_path_buf()]);
        [&self.takes, &self.makes, &self.fills].into_iter().any(|p| within(&shown, p) || p.iter().any(|x| x.parent().is_some_and(|d| shown.contains(d))))
    }

    /// One of the files lies `there`.
    pub fn any(&self, there: impl Fn(&Path) -> bool) -> bool {
        [&self.reads, &self.takes, &self.makes, &self.fills].into_iter().flatten().any(|p| there(p))
    }
}

/// A path of `a` is one of `b`, lies in one or holds one.
fn related(a: &Paths, b: &Paths) -> bool { within(a, b) || within(b, a) }

/// A path of `a` is one of `b` or lies in one.
fn within(a: &Paths, b: &Paths) -> bool { !b.is_empty() && a.iter().any(|p| p.ancestors().any(|x| b.contains(x))) }

/// As the paths are compared: case aside, and by the real folder, since a junction or a mapped drive gives it another name.
/// A selection mostly comes from one folder, which is asked for once.
fn real(paths: &[PathBuf]) -> Paths {
    let mut folders = HashMap::new();
    paths.iter().map(|p| {
        let path = match (p.parent(), p.file_name()) {
            (Some(dir), Some(name)) => folders.entry(dir)
                .or_insert_with(|| crate::exact::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf())).join(name),
            _ => p.clone(),
        };
        PathBuf::from(crate::clipcue::key(&path))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf { PathBuf::from(s) }
    fn delete(s: &[&str]) -> Touches { Touches::delete(&s.iter().map(|s| p(s)).collect::<Vec<_>>()) }
    fn copy(from: &[&str], to: &str) -> Touches { Touches::paste(&from.iter().map(|s| p(s)).collect::<Vec<_>>(), &p(to), false) }
    fn cut(from: &[&str], to: &str) -> Touches { Touches::paste(&from.iter().map(|s| p(s)).collect::<Vec<_>>(), &p(to), true) }

    #[test]
    fn jobs_on_different_files_run_side_by_side() {
        let running = delete(&[r"Q:\old\a", r"Q:\old\b.txt"]);
        assert!(!running.meets(&copy(&[r"Q:\work\x.txt"], r"Q:\out")), "a copy while something else is deleted");
        assert!(!running.meets(&copy(&[r"Q:\work\x.txt"], r"Q:\old")), "a new file in the folder something is deleted from");
        assert!(!running.meets(&cut(&[r"Q:\old\c.txt"], r"R:\out")));
        assert!(!running.meets(&delete(&[r"Q:\old\ab"])), "a name that only begins alike");
        assert!(!copy(&[r"Q:\work\x.txt"], r"Q:\out").meets(&copy(&[r"Q:\work\x.txt"], r"R:\out")), "the same file copied to two places");
        assert!(!copy(&[r"Q:\a\x.txt"], r"Q:\out").meets(&copy(&[r"Q:\a\y.txt"], r"Q:\out")));
    }

    #[test]
    fn jobs_on_the_same_files_take_turns() {
        let running = delete(&[r"Q:\old\a", r"Q:\old\b.txt"]);
        assert!(running.meets(&copy(&[r"Q:\OLD\B.txt"], r"Q:\out")), "a copy of what is being deleted, case aside");
        assert!(running.meets(&copy(&[r"Q:\old\a\deep\x.txt"], r"Q:\out")), "a copy out of a folder being deleted");
        assert!(running.meets(&copy(&[r"Q:\old"], r"Q:\out")), "a copy of the folder something is deleted from");
        assert!(running.meets(&copy(&[r"Q:\x.txt"], r"Q:\old\a")), "a copy into a folder being deleted");
        assert!(copy(&[r"Q:\a\x"], r"Q:\out").meets(&copy(&[r"Q:\b\X"], r"Q:\out")), "the same name made twice");
        assert!(copy(&[r"Q:\a\x"], r"Q:\out").meets(&cut(&[r"Q:\a\x"], r"R:\out")), "a move of what is being copied");
    }

    #[test]
    fn unpacking_into_a_folder_keeps_it_to_itself_for_new_things_only() {
        let here = Touches::fill(&[p(r"Q:\in\a.zip")], &[p(r"Q:\in")]);
        assert!(here.meets(&copy(&[r"Q:\b\x"], r"Q:\in")), "both may take the same name");
        assert!(here.meets(&Touches::fill(&[p(r"Q:\in\b.zip")], &[p(r"Q:\in")])));
        assert!(here.meets(&delete(&[r"Q:\in"])) && here.meets(&copy(&[r"Q:\in"], r"Q:\out")), "the folder itself");
        assert!(!here.meets(&copy(&[r"Q:\b\x"], r"Q:\out")) && !here.meets(&delete(&[r"Q:\in\old"])) && !here.meets(&copy(&[r"Q:\in\x"], r"Q:\out")));
        assert!(here.meets(&delete(&[r"Q:\in\a.zip"])), "the archive is being read");
    }

    #[test]
    fn a_folder_changes_when_something_in_it_does() {
        let job = copy(&[r"Q:\a\x.txt"], r"Q:\out");
        assert!(job.changes(&p(r"Q:\out")) && job.changes(&p(r"Q:\out\x.txt")) && !job.changes(&p(r"Q:\a")));
        assert!(!job.changes(&p(r"Q:\")), "deep below: the rows there stay as they are");
        assert!(job.any(|p| p.starts_with(r"q:\a")) && !job.any(|p| p.starts_with(r"r:\")));
    }
}
