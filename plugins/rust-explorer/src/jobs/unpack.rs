//! Unpacking: straight into a folder, or into a new one with the archive's name. Nothing that is already there is written over.
use super::{Order, Progress, Touches, walk::{JobProduct, JobError, free_name, spawn}};
use crate::{exact as fs, undo::UndoAction, zipx::{self, Tops, password_text}};
use sevenz_rust2::{Archive, ArchiveReader, EncoderMethod, Error, Password};
use std::{path::{Path, PathBuf}, sync::atomic::Ordering::Relaxed};
use winy_common::tf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum To { Here, Folder }

/// One archive to unpack in the folder `dir`. `names`: only these things of a browsed ZIP; empty: everything.
pub struct Unpack { pub file: PathBuf, pub names: Vec<String>, pub dir: PathBuf }

/// The name of the folder for what is in the archive `file`.
pub fn folder_name(file: &Path) -> String {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    match stem.trim_end_matches(['.', ' ']) { // Windows would drop these
        "" => "Archive".into(),
        name => zipx::plain_name(name),
    }
}

pub fn extract(h: isize, archives: Vec<Unpack>, to: To) -> bool {
    let what = tf!("Распаковка {}", "Extracting {}", ja: "{} を展開中", pt: "Extraindo {}", zh: "正在解压 {}", es: "Extrayendo {}", de: "{} wird entpackt", fr: "Extraction de {}", tr: "{} çıkarılıyor", tw: "正在解壓縮 {}", uk: "Розпакування {}", id: "Mengekstrak {}", archives.iter().map(|a| a.file.file_name().unwrap_or_default().to_string_lossy()).collect::<Vec<_>>().join(", "));
    let files: Vec<PathBuf> = archives.iter().map(|a| a.file.clone()).collect();
    let touches = match to {
        To::Here => Touches::fill(&files, &archives.iter().map(|a| a.dir.clone()).collect::<Vec<_>>()),
        // the name, and the one it gets when that is taken: a cancelled job removes its folder with all that is in it
        To::Folder => Touches::make(&files, &archives.iter().flat_map(|a| {
            let name = folder_name(&a.file);
            [a.dir.join(&name), free_name(&a.dir, &name, true)]
        }).collect::<Vec<_>>()),
    };
    spawn(h, Order { what, touches, cut: None }, move |p| extract_now(&archives, to, p))
}

/// An archive that cannot be unpacked does not keep the others from it. What a cancelled one had written goes again.
pub(super) fn extract_now(archives: &[Unpack], to: To, p: &Progress) -> Result<JobProduct, JobError> {
    p.total_files.store(archives.len() as u64, Relaxed);
    let (mut made, mut errors) = (vec![], vec![]);
    for a in archives {
        if !p.wait() { break; }
        p.set_current(&a.file);
        let (new, r) = unpack(a, to, p);
        if r.is_err() && p.cancelled() {
            for n in &new { let _ = if fs::is_dir(n) { fs::remove_dir_all(n) } else { fs::remove_file(n) }; }
            break;
        }
        made.extend(new.into_iter().filter(|n| fs::symlink_metadata(n).is_ok()));
        match r {
            Ok(()) => _ = p.files.fetch_add(1, Relaxed),
            Err(e) => errors.push(format!("{}: {e}", a.file.display())),
        }
    }
    if errors.len() > 8 { // the box has to fit on the screen
        errors.truncate(8);
        errors.push("\u{2026}".into());
    }
    let error = errors.join("\n");
    match (made.is_empty(), error.is_empty()) {
        (true, true) => Ok(JobProduct::None),
        (true, false) => Err(error.into()),
        (false, true) => Ok(JobProduct::Undo(UndoAction::Unpacked(made))),
        (false, false) => Ok(JobProduct::Partial(UndoAction::Unpacked(made), error)),
    }
}

/// What is new on the disk now, also after an error.
fn unpack(a: &Unpack, to: To, p: &Progress) -> (Vec<PathBuf>, Result<(), String>) {
    let ready = match Ready::new(&a.file, &a.names) { Ok(r) => r, Err(e) => return (vec![], Err(e)) };
    let name = folder_name(&a.file);
    // the archive already holds everything in a folder with its name: not one more around it
    let own = to == To::Folder && ready.only_folder().is_none_or(|f| f.to_lowercase() != name.to_lowercase());
    let mut tops = Tops::new(&if own { free_name(&a.dir, &name, true) } else { a.dir.clone() });
    let r = ready.run(&a.file, &mut tops, p);
    (if own { vec![tops.out] } else { tops.made }, r)
}

/// An archive that was looked at: what cannot be unpacked at all is refused before anything is written.
enum Ready { Zip(zipx::Plan), Seven(Archive) }

impl Ready {
    fn new(file: &Path, names: &[String]) -> Result<Ready, String> {
        if !file.extension().is_some_and(|e| e.eq_ignore_ascii_case("7z")) { return zipx::plan(file, names).map(Ready::Zip); }
        let list = Archive::open(file).map_err(|e| match e {
            Error::PasswordRequired | Error::MaybeBadPassword(_) => password_text().to_string(),
            Error::UnsupportedCompressionMethod(m) if m.contains("AES") => password_text().to_string(), // the names are encrypted too
            e => e.to_string(),
        })?;
        for c in list.blocks.iter().flat_map(|b| &b.coders) {
            let id = c.encoder_method_id();
            if id == EncoderMethod::ID_AES256_SHA256 { return Err(password_text().into()); }
            if !can_read(id) { return Err(zipx::method_text(EncoderMethod::by_id(id).map_or_else(|| format!("{id:02X?}"), |m| m.name().into()))); }
        }
        for f in &list.files {
            zipx::safe_path(Path::new(""), f.name())?;
        }
        Ok(Ready::Seven(list))
    }

    fn only_folder(&self) -> Option<String> {
        match self {
            Ready::Zip(plan) => plan.only_folder(),
            Ready::Seven(list) => {
                let all: Vec<_> = list.files.iter().filter_map(|f| Some((zipx::safe_path(Path::new(""), f.name()).ok()??, f.is_directory()))).collect();
                zipx::only_folder(all.iter().map(|(p, dir)| (p.as_path(), *dir)))
            }
        }
    }

    fn run(self, file: &Path, tops: &mut Tops, p: &Progress) -> Result<(), String> {
        match self {
            Ready::Zip(plan) => {
                p.total_bytes.fetch_add(plan.size(), Relaxed);
                plan.run(tops, |n| { p.bytes.fetch_add(n, Relaxed); p.wait() })
            }
            Ready::Seven(list) => run_7z(list, file, tops, p).map_err(|e| e.to_string()),
        }
    }
}

/// The 7z methods built into Winy, see the features of `sevenz-rust2` in Cargo.toml.
pub(super) fn can_read(method: &[u8]) -> bool {
    type M = EncoderMethod;
    [M::ID_COPY, M::ID_LZMA, M::ID_LZMA2, M::ID_PPMD, M::ID_BZIP2, M::ID_DEFLATE, M::ID_DELTA, M::ID_BCJ_X86, M::ID_BCJ2, M::ID_BCJ_PPC, M::ID_BCJ_IA64,
        M::ID_BCJ_ARM, M::ID_BCJ_ARM64, M::ID_BCJ_ARM_THUMB, M::ID_BCJ_SPARC, M::ID_BCJ_RISCV].contains(&method)
}

/// The library's own way to the files would let a drive letter inside a name ("a/D:/x") leave the folder: ours, as for ZIP.
fn run_7z(list: Archive, file: &Path, tops: &mut Tops, p: &Progress) -> Result<(), Error> {
    p.total_bytes.fetch_add(list.files.iter().fold(0, |n, f| n.saturating_add(f.size())), Relaxed);
    let mark = zipx::zone_of(file);
    fs::create_dir_all(&tops.out)?;
    let source = fs::File::open(file)?;
    ArchiveReader::from_archive(list, source, Password::empty()).for_each_entries(|entry, data| {
        let Some(rel) = zipx::safe_path(Path::new(""), entry.name()).map_err(|e| Error::Other(e.into()))? else { return Ok(true) };
        let path = tops.place(&rel, entry.is_directory());
        if entry.is_directory() {
            fs::create_dir_all(&path)?;
            return Ok(true);
        }
        if let Some(d) = path.parent() { fs::create_dir_all(d)?; }
        let path = zipx::unused(path);
        let mut out = zipx::create_new(&path)?;
        std::io::copy(&mut Stoppable(data, p), &mut out)?;
        if let Some(m) = &mark { zipx::zone_put(&path, m); } // before the time: this counts as writing the file
        let time = entry.last_modified_date();
        // later than what a SystemTime can hold (as file time): left alone
        if entry.has_last_modified_date && u64::from(time) < 1 << 63 { let _ = out.set_modified(time.into()); }
        Ok(true)
    })
}

/// A 7z entry's data that stops when the job is cancelled (and waits while it is paused).
struct Stoppable<'a>(&'a mut dyn std::io::Read, &'a Progress);

impl std::io::Read for Stoppable<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        // not `Interrupted`: io::copy would just try again
        if !self.1.wait() { return Err(std::io::Error::other("cancelled")); }
        let n = self.0.read(buf)?;
        self.1.bytes.fetch_add(n as u64, Relaxed);
        Ok(n)
    }
}

/// Everything in `archive` into `out`.
#[cfg(test)]
pub(super) fn extract_one(archive: &Path, out: &Path) -> Result<(), String> {
    Ready::new(archive, &[])?.run(archive, &mut Tops::new(out), &Progress::new(String::new()))
}
