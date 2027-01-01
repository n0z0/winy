//! WMI queries and Defender preference mutations (`root\Microsoft\Windows\Defender` and DeviceGuard).

use super::*;

pub(super) fn wmi_connect_ns(ns: &str) -> Option<windows::Win32::System::Wmi::IWbemServices> {
    use windows::{
        Win32::System::{
            Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE},
            Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE},
            Wmi::{IWbemLocator, WbemLocator},
        },
        core::BSTR,
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let loc: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
        let svc = loc.ConnectServer(&BSTR::from(ns), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None).ok()?;
        CoSetProxyBlanket(&svc, RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE).ok()?;
        Some(svc)
    }
}

pub(super) fn wmi_first(svc: &windows::Win32::System::Wmi::IWbemServices, wql: &str) -> Option<windows::Win32::System::Wmi::IWbemClassObject> {
    use windows::{
        Win32::System::Wmi::{IEnumWbemClassObject, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_INFINITE},
        core::BSTR,
    };
    unsafe {
        let e: IEnumWbemClassObject = svc.ExecQuery(&BSTR::from("WQL"), &BSTR::from(wql), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None).ok()?;
        let mut objs = [None];
        let mut n = 0;
        let _ = e.Next(WBEM_INFINITE, &mut objs, &mut n);
        objs[0].take()
    }
}

pub(super) fn wmi_get(o: &windows::Win32::System::Wmi::IWbemClassObject, prop: &str) -> Option<windows::Win32::System::Variant::VARIANT> {
    use windows::Win32::System::Variant::VARIANT;
    let mut v = VARIANT::default();
    unsafe { o.Get(&windows::core::HSTRING::from(prop), 0, &mut v, None, None).ok().map(|_| v) }
}

/// Windows has no value for it: not the same as no answer.
pub(super) fn wmi_is_null(o: &windows::Win32::System::Wmi::IWbemClassObject, prop: &str) -> bool {
    use windows::Win32::System::Variant::{VT_EMPTY, VT_NULL};
    wmi_get(o, prop).is_some_and(|v| matches!(v.vt(), VT_EMPTY | VT_NULL))
}

pub(super) fn wmi_bool(o: &windows::Win32::System::Wmi::IWbemClassObject, prop: &str) -> Option<bool> {
    use windows::Win32::System::Variant::{VARIANT_NOVALUEPROP, VT_BOOL, VT_EMPTY, VT_NULL, VariantChangeType};
    let v = wmi_get(o, prop)?;
    if matches!(v.vt(), VT_EMPTY | VT_NULL) {
        return None;
    }
    let mut out = windows::Win32::System::Variant::VARIANT::default();
    unsafe {
        VariantChangeType(&mut out, &v, VARIANT_NOVALUEPROP, VT_BOOL).ok()?;
        Some(out.Anonymous.Anonymous.Anonymous.boolVal.as_bool())
    }
}

pub(super) fn wmi_u8(o: &windows::Win32::System::Wmi::IWbemClassObject, prop: &str) -> Option<u8> {
    use windows::Win32::System::Variant::{VARIANT_NOVALUEPROP, VT_EMPTY, VT_I8, VT_NULL, VariantChangeType};
    let v = wmi_get(o, prop)?;
    if matches!(v.vt(), VT_EMPTY | VT_NULL) {
        return None;
    }
    let mut out = windows::Win32::System::Variant::VARIANT::default();
    unsafe {
        VariantChangeType(&mut out, &v, VARIANT_NOVALUEPROP, VT_I8).ok()?;
        u8::try_from(out.Anonymous.Anonymous.Anonymous.llVal).ok()
    }
}

pub(super) fn wmi_str(o: &windows::Win32::System::Wmi::IWbemClassObject, prop: &str) -> Option<String> {
    use windows::Win32::System::Variant::{VARIANT_NOVALUEPROP, VT_BSTR, VT_EMPTY, VT_NULL, VariantChangeType};
    let v = wmi_get(o, prop)?;
    if matches!(v.vt(), VT_EMPTY | VT_NULL) {
        return None;
    }
    let mut out = windows::Win32::System::Variant::VARIANT::default();
    unsafe {
        VariantChangeType(&mut out, &v, VARIANT_NOVALUEPROP, VT_BSTR).ok()?;
        let s = String::from_utf16(&out.Anonymous.Anonymous.Anonymous.bstrVal).ok()?;
        (!s.is_empty()).then_some(s)
    }
}

pub(super) fn wmi_i32_list(o: &windows::Win32::System::Wmi::IWbemClassObject, prop: &str) -> Option<Vec<i32>> {
    use windows::Win32::System::{
        Ole::{SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound},
        Variant::{VT_ARRAY, VT_I4, VT_UI4},
    };
    let v = wmi_get(o, prop)?;
    let vt = v.vt();
    if vt != (VT_ARRAY | VT_I4) && vt != (VT_ARRAY | VT_UI4) {
        return None;
    }
    unsafe {
        let sa = v.Anonymous.Anonymous.Anonymous.parray;
        if sa.is_null() {
            return Some(vec![]);
        }
        let lo = SafeArrayGetLBound(sa, 1).ok()?;
        let hi = SafeArrayGetUBound(sa, 1).ok()?;
        let mut out = Vec::new();
        for i in lo..=hi {
            let mut val = 0i32;
            if SafeArrayGetElement(sa, &i, &mut val as *mut _ as *mut c_void).is_ok() {
                out.push(val);
            }
        }
        Some(out)
    }
}

pub(super) fn wmi_str_list(o: &windows::Win32::System::Wmi::IWbemClassObject, prop: &str) -> Option<Vec<String>> {
    use windows::{
        Win32::System::{
            Ole::{SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound},
            Variant::{VT_ARRAY, VT_BSTR},
        },
        core::BSTR,
    };
    let v = wmi_get(o, prop)?;
    if v.vt() != (VT_ARRAY | VT_BSTR) {
        return None;
    }
    unsafe {
        let sa = v.Anonymous.Anonymous.Anonymous.parray;
        if sa.is_null() {
            return Some(vec![]);
        }
        let lo = SafeArrayGetLBound(sa, 1).ok()?;
        let hi = SafeArrayGetUBound(sa, 1).ok()?;
        let mut out = Vec::new();
        for i in lo..=hi {
            let mut raw = BSTR::new();
            if SafeArrayGetElement(sa, &i, &mut raw as *mut _ as *mut c_void).is_ok() {
                let s = raw.to_string();
                if s.starts_with("N/A:") {
                    return None; // Defender masks exclusions for non-admin callers
                }
                if !s.is_empty() {
                    out.push(s);
                }
            }
        }
        Some(out)
    }
}

/// Whether a method that gave `o` back says no. No number at all is no answer: Defender leaves it out even when it did what it was asked.
fn refused(o: &windows::Win32::System::Wmi::IWbemClassObject) -> bool {
    use windows::Win32::System::Variant::{VARIANT, VARIANT_NOVALUEPROP, VT_EMPTY, VT_I8, VT_NULL, VariantChangeType};
    let Some(v) = wmi_get(o, "ReturnValue").filter(|v| !matches!(v.vt(), VT_EMPTY | VT_NULL)) else { return false };
    let mut n = VARIANT::default();
    unsafe { VariantChangeType(&mut n, &v, VARIANT_NOVALUEPROP, VT_I8).is_err() || n.Anonymous.Anonymous.Anonymous.llVal != 0 }
}

/// Whether it is so within two seconds.
pub(super) fn soon(is: impl Fn() -> bool) -> bool {
    (0..20).any(|i| {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        is()
    })
}

/// Does `act` again while Defender is away. Every month or so it puts a new version of itself in place and does nothing it is asked
/// for 8 to 16 seconds (measured): that is no refusal.
pub(super) fn patiently(act: impl Fn() -> bool) -> bool {
    again(act, away, std::time::Duration::from_secs(1), std::time::Duration::from_secs(30))
}

/// It may go just after `away` was asked, or come back just before: one more try then.
fn again(act: impl Fn() -> bool, away: impl Fn() -> bool, pause: std::time::Duration, most: std::time::Duration) -> bool {
    let (begin, mut before) = (std::time::Instant::now(), false);
    loop {
        if act() {
            return true;
        }
        let now = away();
        if !(now || before) || begin.elapsed() >= most {
            return false;
        }
        before = now;
        std::thread::sleep(pause);
    }
}

/// Its service does not run at this moment, or nobody answers.
fn away() -> bool {
    let on = || wmi_bool(&wmi_first(&wmi_connect_ns(DEFENDER_NS)?, "SELECT AMServiceEnabled FROM MSFT_MpComputerStatus")?, "AMServiceEnabled");
    on() != Some(true)
}

/// False: it was refused. True only says that it was not, since Tamper Protection or a policy can refuse without a word: whoever
/// calls this has to look at what is there afterwards.
fn wmi_exec_mp(method: &str, prop: &str, val: windows::Win32::System::Variant::VARIANT) -> bool {
    use windows::{
        Win32::System::Wmi::IWbemClassObject,
        core::{BSTR, HSTRING},
    };
    let Some(svc) = wmi_connect_ns(DEFENDER_NS) else { return false };
    unsafe {
        let mut cls: Option<IWbemClassObject> = None;
        if svc.GetObject(&BSTR::from("MSFT_MpPreference"), Default::default(), None, Some(&mut cls), None).is_err() {
            return false;
        }
        let Some(cls) = cls else { return false };
        let mut in_sig: Option<IWbemClassObject> = None;
        if cls.GetMethod(&HSTRING::from(method), 0, &mut in_sig, std::ptr::null_mut()).is_err() {
            return false;
        }
        let Some(in_sig) = in_sig else { return false };
        let Ok(in_inst) = in_sig.SpawnInstance(0) else { return false };
        if in_inst.Put(&HSTRING::from(prop), 0, &val, 0).is_err() {
            return false;
        }
        let mut out: Option<IWbemClassObject> = None;
        if svc.ExecMethod(&BSTR::from("MSFT_MpPreference"), &BSTR::from(method), Default::default(), None, &in_inst, Some(&mut out), None).is_err() {
            return false;
        }
        !out.is_some_and(|o| refused(&o))
    }
}

/// What Defender has for this setting now.
fn mp_now(prop: &str) -> Option<windows::Win32::System::Wmi::IWbemClassObject> {
    wmi_first(&wmi_connect_ns(DEFENDER_NS)?, &format!("SELECT {prop} FROM MSFT_MpPreference"))
}

pub(super) fn wmi_set_mp_bool(prop: &str, value: bool) -> bool {
    use windows::Win32::System::Variant::{VARIANT, VT_BOOL};
    let given = || {
        let mut v = VARIANT::default();
        unsafe {
            let inner = &mut *v.Anonymous.Anonymous;
            inner.vt = VT_BOOL;
            inner.Anonymous.boolVal = value.into();
        }
        v
    };
    patiently(|| wmi_exec_mp("Set", prop, given()) && soon(|| mp_now(prop).and_then(|o| wmi_bool(&o, prop)) == Some(value)))
}

pub(super) fn wmi_set_mp_u8(prop: &str, value: u8) -> bool {
    use windows::Win32::System::Variant::{VARIANT, VT_UI1};
    let given = || {
        let mut v = VARIANT::default();
        unsafe {
            let inner = &mut *v.Anonymous.Anonymous;
            inner.vt = VT_UI1;
            inner.Anonymous.bVal = value;
        }
        v
    };
    patiently(|| wmi_exec_mp("Set", prop, given()) && soon(|| mp_now(prop).and_then(|o| wmi_u8(&o, prop)) == Some(value)))
}

/// As `wmi_exec_mp`: the lists themselves say whether it was done.
pub(super) fn wmi_mp_exclusion(add: bool, property: &str, value: &str) -> bool {
    use windows::{
        Win32::System::{
            Ole::{SafeArrayCreateVector, SafeArrayPutElement},
            Variant::{VARIANT, VT_ARRAY, VT_BSTR},
        },
        core::BSTR,
    };
    unsafe {
        let sa = SafeArrayCreateVector(VT_BSTR, 0, 1);
        if sa.is_null() {
            return false;
        }
        let b = BSTR::from(value);
        let raw = b.into_raw();
        let idx = 0i32;
        let put = SafeArrayPutElement(sa, &idx, raw as *const c_void);
        drop(BSTR::from_raw(raw));
        if put.is_err() {
            let _ = windows::Win32::System::Ole::SafeArrayDestroy(sa);
            return false;
        }
        let mut v = VARIANT::default();
        let inner = &mut *v.Anonymous.Anonymous;
        inner.vt = VT_ARRAY | VT_BSTR;
        inner.Anonymous.parray = sa; // VARIANT::drop calls VariantClear, freeing the SAFEARRAY
        wmi_exec_mp(if add { "Add" } else { "Remove" }, property, v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, time::Duration};

    #[test]
    fn a_defender_that_is_away_is_asked_again() {
        let (tries, asked) = (Cell::new(0), Cell::new(0));
        let next = |c: &Cell<usize>| c.replace(c.get() + 1);
        // `works`: which try does it; `away`: what is said after each that did not
        let run = |works: usize, away: &[bool], most: u64| {
            tries.set(0);
            asked.set(0);
            let ok = again(|| next(&tries) == works, || away.get(next(&asked)).copied().unwrap_or(false), Duration::ZERO, Duration::from_millis(most));
            (ok, tries.get())
        };
        assert_eq!(run(0, &[], 5000), (true, 1));
        assert_eq!(run(9, &[false], 5000), (false, 1), "refused: said at once");
        assert_eq!(run(3, &[true, true, true], 5000), (true, 4));
        assert_eq!(run(2, &[true, false], 5000), (true, 3), "it came back in between");
        assert_eq!(run(9, &[true, false, false], 5000), (false, 3), "back, and it says no");
        assert_eq!(run(9, &[true; 20], 0), (false, 1), "not for ever");
    }
}
