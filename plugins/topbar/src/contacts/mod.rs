//! Keeps the list of what programs contact (`common::contacts`), Windows' own ones like all others: a valid signature says who
//! made a program, not what it sends. Nobody is asked and nothing is blocked here; when usage data got out for the first time it
//! goes to the notices.
use super::*;
use std::{collections::HashSet, net::IpAddr, sync::Mutex, time::{Duration, Instant}};
use winy_common::{contacts::{self, Contact, Purpose, local_ip, local_name, purpose}, notices::{self, Kind, Notice}};

mod etw;
mod who;
use etw::Seen;

const SESSION: &str = "Winy-Contacts";
const WRITE_AFTER: Duration = Duration::from_secs(30);
/// A program that asked for a name before the bar began does not ask again.
const SETTLED: Duration = Duration::from_secs(600);
const REMEMBER: usize = 4096;

static RUNS: AtomicBool = AtomicBool::new(false);
static WRITING: AtomicBool = AtomicBool::new(false);
static NEW: Mutex<Vec<Contact>> = Mutex::new(Vec::new());

/// What the events of one session have shown so far.
struct Book {
    who: who::Who,
    /// address -> (when, the name it was last given for)
    names: HashMap<IpAddr, (u64, String)>,
    count: u64,
    unnamed: HashSet<(u32, IpAddr)>,
    since: Instant,
}

impl Book {
    fn remember(&mut self, name: &str, ips: &[IpAddr]) {
        self.count += 1;
        if self.names.len() > REMEMBER {
            let old = self.count.saturating_sub(REMEMBER as u64 / 4);
            self.names.retain(|_, (at, _)| *at > old);
        }
        for ip in ips {
            self.names.insert(*ip, (self.count, name.into()));
        }
    }

    /// The address and how often it was contacted by this. None: not to be written down.
    fn place(&mut self, seen: &Seen, settled: bool) -> Option<(u32, String, u64, u64, bool)> {
        match seen {
            Seen::Name { name, .. } if local_name(name) => None,
            Seen::Name { pid, name, ips, reached } => {
                let name = name.trim_end_matches('.').to_ascii_lowercase();
                self.remember(&name, ips);
                Some((*pid, name, 1, 0, *reached))
            }
            Seen::Sent { to, .. } if local_ip(*to) => None,
            Seen::Sent { pid, to, bytes, begins } => {
                if let Some((_, name)) = self.names.get(to) {
                    return (*bytes > 0).then(|| (*pid, name.clone(), 0, *bytes as u64, true));
                }
                if self.unnamed.len() > REMEMBER {
                    self.unnamed.clear();
                }
                let new = *begins && settled && self.unnamed.insert((*pid, *to));
                (new || self.unnamed.contains(&(*pid, *to))).then(|| (*pid, String::new(), u64::from(new), *bytes as u64, true))
            }
        }
    }

    fn take(&mut self, seen: Seen) -> Option<Contact> {
        let (pid, to, times, sent, reached) = self.place(&seen, self.since.elapsed() >= SETTLED)?;
        let p = self.who.is(pid);
        // what a person visits is nobody's business
        if p.by_person && matches!(purpose(&to), Purpose::Other | Purpose::Number) {
            return None;
        }
        Some(Contact { program: p.name, file: p.file, to, times, sent, reached, ..Contact::default() })
    }
}

fn put(list: &mut Vec<Contact>, c: Contact) {
    match list.iter_mut().rfind(|x| x.to == c.to && x.program == c.program) {
        Some(x) => (x.times, x.sent, x.reached) = (x.times + c.times, x.sent + c.sent, x.reached || c.reached),
        None => list.push(c),
    }
}

/// Runs or not, as the switch in Settings says.
pub(crate) fn follow(bar: HWND) {
    if !contacts::on() {
        return stop();
    }
    if RUNS.swap(true, Relaxed) {
        return;
    }
    let bar = bar as usize;
    let started = shared::spawn(move || {
        let mut book = Book { who: who::Who::new(), names: HashMap::new(), count: 0, unnamed: HashSet::new(), since: Instant::now() };
        let _ = etw::run(SESSION, |seen| {
            if let Some(c) = book.take(seen) {
                put(&mut NEW.lock().unwrap(), c);
                write_soon(bar);
            }
        });
        RUNS.store(false, Relaxed);
    });
    if !started {
        RUNS.store(false, Relaxed);
    }
}

/// Windows would keep the session after the bar.
pub(crate) fn stop() {
    if RUNS.load(Relaxed) {
        etw::stop(SESSION);
    }
}

/// Many events, few writes: one file at most every half minute.
fn write_soon(bar: usize) {
    shared::spawn_one(&WRITING, move || {
        static SIGNERS: Mutex<Option<who::Signers>> = Mutex::new(None);
        std::thread::sleep(WRITE_AFTER);
        let mut new = std::mem::take(&mut *NEW.lock().unwrap());
        {
            let mut s = SIGNERS.lock().unwrap();
            let s = s.get_or_insert_default();
            new.iter_mut().for_each(|c| c.by = s.of(&c.file));
        }
        let told: Vec<Notice> = contacts::add(new).into_iter().map(|c| Notice { command: c.to, by: c.by, ..Notice::new(Kind::Usage, &c.program, &c.file) }).collect();
        if !told.is_empty() {
            notices::add(&told);
            unsafe { PostMessageW(bar as HWND, notices::msg(), 0, 0) }; // the mark in the tray
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> Book {
        Book { who: who::Who::new(), names: HashMap::new(), count: 0, unnamed: HashSet::new(), since: Instant::now() }
    }

    fn sent(to: &str, bytes: u32, begins: bool) -> Seen {
        Seen::Sent { pid: 7, to: to.parse().unwrap(), bytes, begins }
    }

    #[test]
    fn what_is_sent_belongs_to_the_name_that_was_asked_for() {
        let mut b = book();
        let ask = Seen::Name { pid: 7, name: "V10.events.data.microsoft.com.".into(), ips: vec!["1.2.3.4".parse().unwrap()], reached: true };
        assert_eq!(b.place(&ask, true), Some((7, "v10.events.data.microsoft.com".into(), 1, 0, true)));
        assert_eq!(b.place(&sent("1.2.3.4", 0, true), true), None, "the lookup counted already");
        assert_eq!(b.place(&sent("1.2.3.4", 900, false), true), Some((7, "v10.events.data.microsoft.com".into(), 0, 900, true)));
        assert_eq!(b.place(&sent("192.168.1.9", 900, true), true), None);
        assert_eq!(b.place(&Seen::Name { pid: 7, name: "printer.local".into(), ips: vec![], reached: true }, true), None);
    }

    #[test]
    fn an_address_without_a_name_counts_once_for_each_place_and_not_right_after_the_start() {
        let mut b = book();
        assert_eq!(b.place(&sent("9.9.9.9", 0, true), false), None);
        assert_eq!(b.place(&sent("9.9.9.9", 50, false), true), None, "its beginning was not seen");
        assert_eq!(b.place(&sent("9.9.9.9", 0, true), true), Some((7, String::new(), 1, 0, true)));
        assert_eq!(b.place(&sent("9.9.9.9", 50, false), true), Some((7, String::new(), 0, 50, true)));
        assert_eq!(b.place(&sent("9.9.9.9", 0, true), true), Some((7, String::new(), 0, 0, true)));
    }

    #[test]
    fn old_names_make_room() {
        let mut b = book();
        for i in 0..REMEMBER as u32 + 10 {
            b.remember("a.example.com", &[IpAddr::from((0x0800_0000 + i).to_be_bytes())]);
        }
        assert!(b.names.len() < REMEMBER && b.names.contains_key(&IpAddr::from((0x0800_0000 + REMEMBER as u32 + 9).to_be_bytes())));
    }

    #[test]
    fn one_place_of_one_program_is_one_line() {
        let c = |to: &str, sent| Contact { program: "a".into(), to: to.into(), times: 1, sent, ..Contact::default() };
        let mut v = vec![];
        [c("x.com", 5), c("y.com", 1), c("x.com", 7)].into_iter().for_each(|x| put(&mut v, x));
        assert_eq!((v.len(), v[0].times, v[0].sent), (2, 2, 12));
    }
}
