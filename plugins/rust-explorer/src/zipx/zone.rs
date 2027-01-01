//! Windows' mark on a file from the internet. What comes out of an archive with that mark gets it too, as with Windows' own
//! "Extract all": without it a program packed in an archive would start without a question from SmartScreen.
use crate::exact as fs;
use std::path::{Path, PathBuf};

fn stream(path: &Path) -> PathBuf {
    let mut s = fs::exact(path).into_owned().into_os_string();
    s.push(":Zone.Identifier");
    s.into()
}

/// The mark for what is in `archive`, None when it has none: the zone alone, not the address the archive came from.
pub fn of(archive: &Path) -> Option<String> {
    let text = std::fs::read(stream(archive)).ok()?;
    zone_in(&String::from_utf8_lossy(&text)).map(|z| format!("[ZoneTransfer]\r\nZoneId={z}\r\n"))
}

/// 3 is the internet, 4 a site the PC was told not to trust.
fn zone_in(text: &str) -> Option<u8> {
    text.lines().find_map(|l| l.trim().strip_prefix("ZoneId=")?.trim().parse().ok()).filter(|&z| z == 3 || z == 4)
}

pub fn put(path: &Path, mark: &str) {
    let _ = std::fs::write(stream(path), mark); // FAT and exFAT have no place for it
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_strangers_zones_are_passed_on() {
        assert_eq!(zone_in("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://example.com/a.zip\r\n"), Some(3));
        assert_eq!(zone_in("[ZoneTransfer]\nZoneId = 4"), None, "not as Windows writes it");
        assert_eq!(zone_in("ZoneId=4"), Some(4));
        assert_eq!(zone_in("[ZoneTransfer]\r\nZoneId=1\r\n"), None, "the own network");
        assert_eq!(zone_in(""), None);
    }
}
