use super::*;
use super::volume::{seek_penalty};
use super::walk::{Entry, JobProduct, free_name, spawn, walk};
use crate::exact as fs;
use std::{path::{Path, PathBuf}, sync::{atomic::{AtomicU64, Ordering::Relaxed}}};
use winy_common::{t, tf};

// ---------- ZIP / 7z ----------

/// Files at most this big are compressed on worker threads in memory; bigger ones are streamed by the writer itself.
const PAR_MAX: u64 = 64 << 20;

/// Packs `from` into `dir`, as `name` or the next free one.
pub fn zip(h: isize, from: Vec<PathBuf>, dir: PathBuf, name: String) -> bool {
    let dest = free_name(&dir, &name, false);
    let touches = Touches::make(&from, &[dir.join(&name), dest.clone()]);
    let what = tf!("Упаковка {}", "Packing {}", ja: "{} を圧縮中", pt: "Compactando {}", zh: "正在压缩 {}", es: "Comprimiendo {}", de: "{} wird gepackt", fr: "Création de l’archive {}", tr: "{} paketleniyor", tw: "正在壓縮 {}", uk: "Пакування {}", id: "Mengemas {}", dest.file_name().unwrap_or_default().to_string_lossy());
    spawn(h, Order { what, touches, cut: None }, move |p| {
        let dest = free_name(&dir, &name, false); // again: the one before may have taken the name while this one waited
        let r = zip_now(&from, &dest, p).inspect_err(|_| _ = fs::remove_file(&dest));
        if p.cancelled() { return Ok(JobProduct::None); }
        r.map(|_| JobProduct::Invalidate).map_err(Into::into)
    })
}

/// Archive name of an entry: forward slashes, as ZIP wants.
pub(super) fn zip_name(rel: &Path) -> String {
    rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

pub(super) fn zip_now(from: &[PathBuf], dest: &Path, p: &Progress) -> Result<(), String> {
    use crate::zipx::{self, Prepared, Writer};
    let mut entries = vec![];
    let mut taken = std::collections::HashSet::new(); // lowercased: Windows unpacks names that differ in case onto one file
    for src in from {
        let name = src.file_name().ok_or_else(|| format!("{}: no name", src.display()))?.to_string_lossy();
        // search results and the desktop can hold same-named items from different folders: "x.txt", "x (2).txt"...
        let is_dir = fs::is_dir(src);
        let name = (1..).map(|n| crate::new_entry_name(&name, is_dir, n)).find(|n| taken.insert(n.to_lowercase())).unwrap();
        walk(src, PathBuf::from(name), &mut entries).map_err(|e| format!("{}: {e}", src.display()))?;
    }
    entries.retain(|e| e.0 != dest); // packing the folder the archive is written into
    p.total_files.store(entries.iter().filter(|e| e.2.is_some()).count() as u64, Relaxed);
    p.total_bytes.store(entries.iter().filter_map(|e| e.2).sum(), Relaxed);
    let file = fs::File::create(dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    let mut w = Writer::new(std::io::BufWriter::with_capacity(1 << 20, file));
    let err = |e: &dyn std::fmt::Display, path: &Path| format!("{}: {e}", path.display());
    for (src, rel, size) in &entries {
        if size.is_none() {
            w.add_dir(&zip_name(rel), zipx::dos_time(src)).map_err(|e| err(&e, src))?;
        }
    }
    let small: Vec<&Entry> = entries.iter().filter(|e| e.2.is_some_and(|s| s <= PAR_MAX)).collect();
    let hdd = from.iter().any(|p| seek_penalty(p)) || seek_penalty(dest);
    let threads = if hdd { 1 } else { std::thread::available_parallelism().map_or(4, |n| n.get()) };
    let next = AtomicU64::new(0);
    let (tx, rx) = std::sync::mpsc::sync_channel::<Result<Prepared, String>>(threads * 2); // bounded: memory stays small
    let written: Result<(), String> = std::thread::scope(|s| {
        for _ in 0..threads {
            let tx = tx.clone();
            let (small, next) = (&small, &next);
            s.spawn(move || {
                while let Some(e) = small.get(next.fetch_add(1, Relaxed) as usize) {
                    if !p.wait() { break; }
                    let r = zipx::prepare(zip_name(&e.1), &e.0).map_err(|x| format!("{}: {x}", e.0.display()));
                    if tx.send(r).is_err() {
                        break; // the writer gave up
                    }
                }
            });
        }
        drop(tx);
        for r in rx {
            if !p.wait() {
                return Err(t!("Отменено", "Cancelled", ja: "キャンセルされました", pt: "Cancelado", zh: "已取消", es: "Cancelado", de: "Abgebrochen", fr: "Annulé", tr: "İptal edildi", tw: "已取消", uk: "Скасовано", id: "Dibatalkan").to_string());
            }
            let f = r?;
            let n = f.uncompressed_size();
            w.add_prepared(f).map_err(|e| e.to_string())?;
            p.bytes.fetch_add(n, Relaxed);
            p.files.fetch_add(1, Relaxed);
        }
        Ok(())
    });
    written?;
    for (src, rel, _) in entries.iter().filter(|e| e.2.is_some_and(|s| s > PAR_MAX)) {
        if !p.wait() { return Err(t!("Отменено", "Cancelled", ja: "キャンセルされました", pt: "Cancelado", zh: "已取消", es: "Cancelado", de: "Abgebrochen", fr: "Annulé", tr: "İptal edildi", tw: "已取消", uk: "Скасовано", id: "Dibatalkan").to_string()); }
        p.set_current(rel);
        w.add_stream(zip_name(rel), src, |n| { p.bytes.fetch_add(n, Relaxed); p.wait() }).map_err(|e| err(&e, src))?;
        p.files.fetch_add(1, Relaxed);
    }
    w.finish().map_err(|e| err(&e, dest))?;
    Ok(())
}

pub fn is_archive(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip") || e.eq_ignore_ascii_case("7z"))
}
