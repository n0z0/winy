//! Windows' own report of name lookups and of what is sent, as it happens (a trace session, as Sysmon uses it). Only the ids below
//! are asked for: nothing is captured, no driver, no polling, and no content is in it. Needs admin rights, which the bar has.
use std::{ffi::c_void, net::{IpAddr, Ipv6Addr}, ptr::null_mut};
use windows_sys::{Win32::System::Diagnostics::Etw::*, core::GUID};

const DNS: GUID = GUID::from_u128(0x1C95126E_7EEA_49A9_A3FE_A378B03DDB4D);
const NET: GUID = GUID::from_u128(0x7DD42A49_5329_4832_8DFD_43D979153A88);
/// A lookup ended.
const LOOKUP: u16 = 3008;
/// TCP sent, TCP connects, UDP sent; the IPv6 ones 16 higher.
const SENT: [u16; 6] = [10, 12, 42, 26, 28, 58];

#[derive(Debug, PartialEq)]
pub(super) enum Seen {
    /// `reached`: there was an answer.
    Name { pid: u32, name: String, ips: Vec<IpAddr>, reached: bool },
    /// `begins`: a new TCP connection, or UDP, which has none.
    Sent { pid: u32, to: IpAddr, bytes: u32, begins: bool },
}

fn text(d: &[u8], at: &mut usize) -> Option<String> {
    let units: Vec<u16> = d.get(*at..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    *at += units.len() * 2 + 2;
    Some(String::from_utf16_lossy(&units))
}

/// "type: 5 www.example.net;::ffff:1.2.3.4;" -> the addresses.
fn addresses(results: &str) -> Vec<IpAddr> {
    results.split(';').filter_map(|r| r.trim().parse::<IpAddr>().ok()).map(|a| a.to_canonical()).collect()
}

/// Only what Windows remembers was asked (DNS_QUERY_NO_WIRE_QUERY, without "not from the cache" and "only from the network"):
/// `Get-DnsClientCache` does that for every name there, and nobody is contacted. No ordinary lookup has it, also not one that the
/// cache answers (seen on Windows 11 and on Server).
fn only_remembered(options: u64) -> bool {
    options & 0x118 == 0x10
}

/// QueryName, QueryType u32, QueryOptions u64, QueryStatus u32, QueryResults.
fn lookup(pid: u32, d: &[u8]) -> Option<Seen> {
    const NOT_ASKED: u32 = 87; // the half of a double lookup that Windows answers with the other one
    let mut at = 0;
    let name = text(d, &mut at)?;
    let options = u64::from_le_bytes(d.get(at + 4..at + 12)?.try_into().ok()?);
    let status = u32::from_le_bytes(d.get(at + 12..at + 16)?.try_into().ok()?);
    if only_remembered(options) {
        return None;
    }
    at += 16;
    let ips = addresses(&text(d, &mut at).unwrap_or_default());
    // an address of zeros is how a block list answers
    let reached = status == 0 && ips.iter().any(|i| !i.is_unspecified());
    (status != NOT_ASKED && !name.is_empty()).then_some(Seen::Name { pid, name, ips, reached })
}

/// PID u32, size u32, then where it goes: 4 or 16 bytes. The header names another process, often the kernel.
fn sent(id: u16, d: &[u8]) -> Option<Seen> {
    let n = |at: usize| Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?));
    let to = if id >= 26 && id != 42 {
        IpAddr::V6(Ipv6Addr::from(<[u8; 16]>::try_from(d.get(8..24)?).ok()?)).to_canonical()
    } else {
        IpAddr::from(<[u8; 4]>::try_from(d.get(8..12)?).ok()?)
    };
    Some(Seen::Sent { pid: n(0)?, to, bytes: n(4)?, begins: !matches!(id, 10 | 26) })
}

struct Sink<F>(F);

unsafe extern "system" fn event<F: FnMut(Seen)>(r: *mut EVENT_RECORD) {
    unsafe {
        let r = &*r;
        if r.UserData.is_null() || r.UserContext.is_null() {
            return;
        }
        let d = std::slice::from_raw_parts(r.UserData as *const u8, r.UserDataLength as usize);
        let id = r.EventHeader.EventDescriptor.Id;
        let seen = match r.EventHeader.ProviderId.data1 {
            p if p == DNS.data1 && id == LOOKUP => lookup(r.EventHeader.ProcessId, d),
            p if p == NET.data1 && SENT.contains(&id) => sent(id, d),
            _ => None,
        };
        if let Some(s) = seen {
            ((*(r.UserContext as *mut Sink<F>)).0)(s);
        }
    }
}

#[repr(C)]
struct Props {
    p: EVENT_TRACE_PROPERTIES,
    name: [u16; 64],
}

fn props() -> Props {
    let mut x: Props = unsafe { std::mem::zeroed() };
    x.p.Wnode.BufferSize = size_of::<Props>() as u32;
    x.p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    x.p.Wnode.ClientContext = 1;
    // a quarter of a megabyte in all, not some for each processor
    (x.p.BufferSize, x.p.MinimumBuffers, x.p.MaximumBuffers) = (32, 4, 8);
    x.p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_NO_PER_PROCESSOR_BUFFERING;
    x.p.FlushTimer = 1; // seconds: a program that ends soon can still be looked up
    x.p.LoggerNameOffset = std::mem::offset_of!(Props, name) as u32;
    x
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Ends the session, also one that a bar left behind when it was killed: Windows keeps it.
pub(super) fn stop(session: &str) {
    unsafe { ControlTraceW(CONTROLTRACE_HANDLE { Value: 0 }, wide(session).as_ptr(), &mut props().p, EVENT_TRACE_CONTROL_STOP) };
}

unsafe fn enable(h: CONTROLTRACE_HANDLE, provider: &GUID, keywords: u64, ids: &[u16]) -> bool {
    // EVENT_FILTER_EVENT_ID: FilterIn u8, reserved u8, count u16, the ids
    let mut only: Vec<u16> = vec![1, ids.len() as u16];
    only.extend(ids);
    let mut filter = EVENT_FILTER_DESCRIPTOR { Ptr: only.as_ptr() as u64, Size: (only.len() * 2) as u32, Type: EVENT_FILTER_TYPE_EVENT_ID };
    let mut p: ENABLE_TRACE_PARAMETERS = unsafe { std::mem::zeroed() };
    (p.Version, p.EnableFilterDesc, p.FilterDescCount) = (ENABLE_TRACE_PARAMETERS_VERSION_2, &mut filter, 1);
    unsafe { EnableTraceEx2(h, provider, EVENT_CONTROL_CODE_ENABLE_PROVIDER, 5, keywords, 0, 0, &p) == 0 }
}

/// Calls `f` for everything seen until `stop(session)`. Err: Windows' error code when it could not begin.
pub(super) fn run<F: FnMut(Seen)>(session: &str, f: F) -> Result<(), u32> {
    stop(session);
    let mut name = wide(session);
    let mut sink = Sink(f);
    unsafe {
        let (mut h, mut p) = (CONTROLTRACE_HANDLE { Value: 0 }, props());
        let e = StartTraceW(&mut h, name.as_ptr(), &mut p.p);
        if e != 0 {
            return Err(e);
        }
        let on = enable(h, &DNS, u64::MAX, &[LOOKUP]) | enable(h, &NET, 0x30, &SENT);
        let mut log: EVENT_TRACE_LOGFILEW = std::mem::zeroed();
        log.LoggerName = name.as_mut_ptr();
        log.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        log.Anonymous2.EventRecordCallback = Some(event::<F>);
        log.Context = &mut sink as *mut Sink<F> as *mut c_void;
        let t = OpenTraceW(&mut log);
        if !on || t.Value == u64::MAX {
            stop(session);
            return Err(windows_sys::Win32::Foundation::GetLastError().max(1));
        }
        let e = ProcessTrace(&t, 1, null_mut(), null_mut());
        CloseTrace(t);
        stop(session);
        if e == 0 { Ok(()) } else { Err(e) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dns(name: &str, status: u32, results: &str) -> Vec<u8> {
        asked(name, 7, status, results)
    }

    fn asked(name: &str, options: u64, status: u32, results: &str) -> Vec<u8> {
        let w = |s: &str| wide(s).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>();
        [w(name), 1u32.to_le_bytes().into(), options.to_le_bytes().into(), status.to_le_bytes().into(), w(results)].concat()
    }

    #[test]
    fn a_lookup_is_read_with_its_addresses() {
        let Some(Seen::Name { pid, name, ips, reached }) = lookup(9, &dns("www.example.com", 0, "type: 5 x.net;::ffff:1.2.3.4;2001:db8::1;")) else { panic!() };
        assert_eq!((pid, name.as_str(), reached), (9, "www.example.com", true));
        assert_eq!(ips, ["1.2.3.4".parse::<IpAddr>().unwrap(), "2001:db8::1".parse().unwrap()]);
        for (status, results) in [(9003, ""), (1460, ""), (0, "::ffff:0.0.0.0;"), (0, "type: 5 x.net;")] {
            assert!(matches!(lookup(9, &dns("a.b", status, results)), Some(Seen::Name { reached: false, .. })), "{status} {results}");
        }
        assert_eq!(lookup(9, &dns("a.b", 87, "")), None);
        assert_eq!((lookup(9, &[]), lookup(9, &dns("a.b", 0, "")[..12])), (None, None));
    }

    #[test]
    fn a_look_into_the_cache_is_no_contact() {
        let seen = |options| lookup(9, &asked("www.example.com", options, 0, "::ffff:1.2.3.4;")).is_some();
        // as Windows wrote them: programs, its own services, a name asked twice; then around the cache or only from the network
        for options in [0, 0x8, 0x34008, 0x0a08_0000_4002_6000, 0x0b00_0000_4000_6008, 0x0100_0000_0000_100a, 0x18, 0x110] {
            assert!(seen(options), "{options:#x}");
        }
        assert!(!seen(0x8010) && !seen(0x10), "Get-DnsClientCache");
    }

    #[test]
    fn what_is_sent_names_the_process_of_the_event_not_of_its_header() {
        let v4: Vec<u8> = [4104u32.to_le_bytes(), 500u32.to_le_bytes(), [1, 1, 1, 1], [10, 0, 0, 31]].concat();
        assert_eq!(sent(10, &v4), Some(Seen::Sent { pid: 4104, to: "1.1.1.1".parse().unwrap(), bytes: 500, begins: false }));
        assert!(matches!(sent(42, &v4), Some(Seen::Sent { bytes: 500, begins: true, .. })), "UDP over IPv4, though its number is above 26");
        let v6: Vec<u8> = [&4104u32.to_le_bytes()[..], &0u32.to_le_bytes(), &"2606:4700::1111".parse::<Ipv6Addr>().unwrap().octets()].concat();
        assert_eq!(sent(28, &v6), Some(Seen::Sent { pid: 4104, to: "2606:4700::1111".parse().unwrap(), bytes: 0, begins: true }));
        assert_eq!((sent(26, &v4), sent(10, &v4[..9])), (None, None));
    }

    /// Needs admin rights and a real Windows: elsewhere there is nothing to see and nothing is checked.
    #[test]
    fn windows_reports_a_lookup_and_a_connection_of_this_process() {
        let session = format!("Winy-Test-{}", std::process::id());
        let (tx, rx) = std::sync::mpsc::channel();
        let s = session.clone();
        let t = std::thread::spawn(move || run(&s, move |x| { let _ = tx.send(x); }));
        std::thread::sleep(std::time::Duration::from_secs(2));
        if t.is_finished() {
            let e = t.join().unwrap().unwrap_err();
            let ci = std::env::var_os("GITHUB_ACTIONS").is_some();
            return assert!(!ci, "the session did not start: {e}");
        }
        let _ = std::net::ToSocketAddrs::to_socket_addrs(&("localhost.example.com", 443));
        let l = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        l.send_to(b"winy", "127.0.0.1:9").unwrap();
        std::thread::sleep(std::time::Duration::from_secs(4));
        stop(&session);
        assert_eq!(t.join().unwrap(), Ok(()));
        let (me, all) = (std::process::id(), rx.try_iter().collect::<Vec<_>>());
        assert!(all.iter().any(|x| matches!(x, Seen::Name { pid, name, .. } if *pid == me && name == "localhost.example.com")), "{all:?}");
        assert!(all.iter().any(|x| matches!(x, Seen::Sent { pid, bytes: 4, .. } if *pid == me)), "{all:?}");
    }

    /// `Get-DnsClientCache` asks for every name in the cache, in the process that answers WMI.
    #[test]
    fn windows_marks_a_look_into_its_cache() {
        if std::env::var_os("GITHUB_ACTIONS").is_none() {
            return;
        }
        let session = format!("Winy-Test-Cache-{}", std::process::id());
        let (tx, rx) = std::sync::mpsc::channel();
        let s = session.clone();
        let t = std::thread::spawn(move || run(&s, move |x| { let _ = tx.send(x); }));
        std::thread::sleep(std::time::Duration::from_secs(2));
        let ask = "$null = Resolve-DnsName www.example.org; \"$(@(Get-DnsClientCache).Count)\"; (Get-Process WmiPrvSE).Id";
        let said = std::process::Command::new("powershell.exe").args(["-NoProfile", "-Command", ask]).output().unwrap().stdout;
        std::thread::sleep(std::time::Duration::from_secs(4));
        stop(&session);
        assert_eq!(t.join().unwrap(), Ok(()));
        let numbers: Vec<u32> = String::from_utf8_lossy(&said).lines().filter_map(|l| l.trim().parse().ok()).collect();
        let (count, wmi) = numbers.split_first().unwrap();
        let all: Vec<Seen> = rx.try_iter().collect();
        assert!(*count > 0 && !wmi.is_empty(), "{numbers:?}");
        assert!(all.iter().any(|x| matches!(x, Seen::Name { name, .. } if name == "www.example.org")), "{all:?}");
        assert!(!all.iter().any(|x| matches!(x, Seen::Name { pid, .. } if wmi.contains(pid))), "{count} names, {all:?}");
    }
}
