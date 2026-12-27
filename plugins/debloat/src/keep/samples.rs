//! Defender sends suspicious files to Microsoft on its own. It stays on, and so does that, unless a company decides otherwise for its
//! PCs (docs/company.md says what that costs): `NoDefenderSamples` = 1 in the policy of Winy. Only the sending stops; without the
//! policy the setting goes back to what it was.
use crate::probe::{Val, data_dir, reg_set, reg_val};
use std::{fs, path::PathBuf};
use winy_common::{install::POLICY_KEY, reg};

const KEY: &str = r"HKLM\SOFTWARE\Policies\Microsoft\Windows Defender\Spynet";
const VALUE: &str = "SubmitSamplesConsent";
const NEVER: u32 = 2;

fn journal() -> PathBuf {
    data_dir().join("undo-samples.txt")
}

pub(crate) fn wanted() -> bool {
    reg::get_dword(POLICY_KEY, "NoDefenderSamples") == Some(1)
}

/// What the policy of Defender says now: true = nothing is sent.
pub(crate) fn off() -> bool {
    reg_val(KEY, VALUE) == Val::Dword(NEVER)
}

/// Some(true): switched off just now, Some(false): given back.
pub(crate) fn follow_policy() -> Option<bool> {
    if !wanted() {
        return (journal().is_file() && undo()).then_some(false);
    }
    let old = match reg_val(KEY, VALUE) {
        Val::Dword(NEVER) | Val::Other => return None,
        Val::Dword(d) => d.to_string(),
        Val::Missing => "-".into(),
    };
    if !journal().is_file() && fs::write(journal(), old).is_err() {
        return None;
    }
    reg_set(KEY, VALUE, NEVER).then_some(true)
}

pub(crate) fn undo() -> bool {
    let Ok(old) = fs::read_to_string(journal()) else { return true };
    // still ours? an administrator may have set something else since
    let ok = !off() || match old.trim().parse() {
        Ok(d) => reg_set(KEY, VALUE, d),
        Err(_) => reg::delete_value(KEY, VALUE),
    };
    ok && fs::remove_file(journal()).is_ok()
}
