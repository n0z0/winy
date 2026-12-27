//! Whether a file is a copy of an office document. Nothing is kept: the files of the same size are compared, and that ends at the
//! first difference.
use std::{fs, io::Read, os::windows::fs::MetadataExt, path::Path, time::{Duration, Instant}};

/// Longer than this nobody waits for a page.
const PATIENCE: Duration = Duration::from_secs(8);
/// A file that is only in the cloud: reading it would download it.
const ONLINE_ONLY: u32 = 0x0040_0000 | 0x0004_0000 | 0x1000;

#[derive(Debug, PartialEq)]
pub enum Found {
    Copy,
    No,
    /// It could not be looked at everywhere.
    Unsure,
}

fn same(a: &Path, b: &Path, until: Instant) -> Option<bool> {
    let (mut a, mut b) = (fs::File::open(a).ok()?, fs::File::open(b).ok()?);
    let (mut x, mut y) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
    loop {
        if Instant::now() > until {
            return None;
        }
        let n = a.read(&mut x).ok()?;
        if n == 0 {
            return Some(b.read(&mut y).ok()? == 0);
        }
        if b.read_exact(&mut y[..n]).is_err() || x[..n] != y[..n] {
            return Some(false);
        }
    }
}

pub fn of(file: &Path, folders: &[String]) -> Found {
    let Ok(meta) = fs::metadata(file) else { return Found::Unsure };
    if meta.len() == 0 || meta.is_dir() {
        return Found::No;
    }
    let until = Instant::now() + PATIENCE;
    let mut unsure = false;
    let mut todo: Vec<_> = folders.iter().map(|f| Path::new(f).to_path_buf()).filter(|f| f.is_dir()).collect();
    while let Some(dir) = todo.pop() {
        if Instant::now() > until {
            return Found::Unsure;
        }
        let Ok(list) = fs::read_dir(&dir) else {
            unsure = true;
            continue;
        };
        for e in list.flatten() {
            // of the entry itself: no file is opened for it
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() && !m.is_symlink() {
                todo.push(e.path());
            } else if m.is_file() && m.len() == meta.len() {
                match if m.file_attributes() & ONLINE_ONLY != 0 { None } else { same(file, &e.path(), until) } {
                    Some(true) => return Found::Copy,
                    Some(false) => {}
                    None => unsure = true,
                }
            }
        }
    }
    if unsure { Found::Unsure } else { Found::No }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_is_known_by_its_content_and_not_by_its_name() {
        let top = std::env::temp_dir().join(format!("winy-office-copy-{}", std::process::id()));
        let office = top.join("Kantor").join("2026");
        fs::create_dir_all(&office).unwrap();
        let big = vec![7u8; 200_000];
        let mut other = big.clone();
        *other.last_mut().unwrap() = 8;
        fs::write(office.join("a.pdf"), &big).unwrap();
        fs::write(office.join("empty"), b"").unwrap();
        for (name, data) in [("copy.pdf", &big), ("a.pdf", &other), ("empty", &vec![])] {
            fs::write(top.join(name), data).unwrap();
        }
        let folders = [top.join("Kantor").to_string_lossy().into_owned(), r"Q:\not\there".into()];
        assert_eq!(of(&top.join("copy.pdf"), &folders), Found::Copy);
        assert_eq!(of(&top.join("a.pdf"), &folders), Found::No, "the same name and size");
        assert_eq!(of(&top.join("empty"), &folders), Found::No);
        assert_eq!(of(&top.join("gone"), &folders), Found::Unsure);
        fs::remove_dir_all(&top).unwrap();
    }
}
