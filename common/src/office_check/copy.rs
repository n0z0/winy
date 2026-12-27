//! Whether a file is a copy of an office document. Nothing is kept: the files of the same size are compared, and that ends at the
//! first difference.
use std::{fs, io::{ErrorKind, Read, Seek, SeekFrom}, os::windows::fs::MetadataExt, path::Path, time::{Duration, Instant}};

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
    if meta.is_dir() {
        return Found::No;
    }
    search(meta.len(), folders, |office, until| same(file, office, until))
}

/// Where a big file is looked at when only its content is known and not its place: a browser's extension sees no more than that.
/// The same places in `extension/guard.js`.
pub fn places(size: u64) -> Vec<(u64, usize)> {
    const PARTS: u64 = 16;
    const PART: u64 = 4096;
    if size <= PARTS * PART {
        return vec![(0, size as usize)];
    }
    (0..PARTS).map(|i| ((u128::from(size - PART) * u128::from(i) / u128::from(PARTS - 1)) as u64, PART as usize)).collect()
}

fn parts(file: &Path, size: u64) -> Option<Vec<u8>> {
    let mut f = fs::File::open(file).ok()?;
    let mut out = vec![];
    for (at, n) in places(size) {
        f.seek(SeekFrom::Start(at)).ok()?;
        let from = out.len();
        out.resize(from + n, 0);
        f.read_exact(&mut out[from..]).ok()?;
    }
    Some(out)
}

/// The same for a file of which a browser tells the size and what stands at `places`. Without that: whether there is any office file of this size.
pub fn like(size: u64, content: Option<&[u8]>, folders: &[String]) -> Found {
    search(size, folders, |office, _| content.map_or(Some(true), |c| parts(office, size).map(|p| p == c)))
}

fn search(size: u64, folders: &[String], is: impl Fn(&Path, Instant) -> Option<bool>) -> Found {
    if size == 0 {
        return Found::No;
    }
    let until = Instant::now() + PATIENCE;
    let mut unsure = false;
    let mut todo: Vec<_> = folders.iter().map(|f| Path::new(f).to_path_buf()).filter(|f| f.is_dir()).collect();
    while let Some(dir) = todo.pop() {
        if Instant::now() > until {
            return Found::Unsure;
        }
        let list = match fs::read_dir(&dir) {
            Ok(l) => l,
            Err(e) => {
                // to whom the folder is closed, such as the borrowed account, its files are not known either
                unsure |= e.kind() != ErrorKind::PermissionDenied;
                continue;
            }
        };
        for e in list.flatten() {
            // of the entry itself: no file is opened for it
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() && !m.is_symlink() {
                todo.push(e.path());
            } else if m.is_file() && m.len() == size {
                match if m.file_attributes() & ONLINE_ONLY != 0 { None } else { is(&e.path(), until) } {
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
    fn the_places_lie_in_the_file() {
        assert_eq!(places(10), [(0, 10)]);
        for size in [65_537, 200_000, 1 << 40] {
            let p = places(size);
            assert_eq!((p.len(), p[0], p[15]), (16, (0, 4096), (size - 4096, 4096)));
        }
    }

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
        let seen = |b: &[u8]| places(b.len() as u64).into_iter().flat_map(|(at, n)| b[at as usize..at as usize + n].to_vec()).collect::<Vec<u8>>();
        assert_eq!(like(200_000, None, &folders), Found::Copy);
        assert_eq!(like(200_001, None, &folders), Found::No);
        assert_eq!(like(200_000, Some(&seen(&big)), &folders), Found::Copy);
        assert_eq!(like(200_000, Some(&seen(&other)), &folders), Found::No, "the last byte is looked at");
        fs::remove_dir_all(&top).unwrap();
    }
}
