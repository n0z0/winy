//! Taking things out of an archive. It is looked at first (`plan`): what cannot be unpacked is refused before anything is written.
use super::{crc32, inflate::inflate, read::{Entry, central_directory, read_at, safe_path, u16_at, u32_at}, unused, write::{from_dos, set_mtime}, zone};
use crate::exact as fs;
use std::{collections::{HashMap, HashSet}, io::{self, BufWriter, Read, Seek, SeekFrom, Write}, path::{Path, PathBuf}};

/// Where the entries of an archive land in the folder `out`: each thing at its top gets a name that is still free there, so nothing
/// that was there before is written over or mixed with what comes out.
pub struct Tops {
    pub out: PathBuf,
    pub made: Vec<PathBuf>, // what is new in `out`
    folders: HashMap<String, PathBuf>, // by their name in the archive in lower case: "Foto" and "foto" are one folder
}

impl Tops {
    pub fn new(out: &Path) -> Tops { Tops { out: out.to_path_buf(), made: vec![], folders: HashMap::new() } }

    /// The path for an entry; `rel` is its path in the archive, checked by `safe_path`. The caller creates it at once.
    pub fn place(&mut self, rel: &Path, dir: bool) -> PathBuf {
        let mut parts = rel.iter();
        let Some(top) = parts.next().map(|n| n.to_string_lossy().into_owned()) else { return self.out.clone() };
        let rest = parts.as_path();
        let alone = rest.as_os_str().is_empty();
        if alone && !dir {
            self.made.push(crate::jobs::free_name(&self.out, &top, false));
            return self.made[self.made.len() - 1].clone();
        }
        let key = top.to_lowercase();
        if !self.folders.contains_key(&key) {
            let path = crate::jobs::free_name(&self.out, &top, true);
            self.made.push(path.clone());
            self.folders.insert(key.clone(), path);
        }
        let folder = &self.folders[&key];
        if alone { folder.clone() } else { folder.join(rest) }
    }
}

/// The one folder that all of `entries` (path, is a folder) lie in.
pub fn only_folder<'a>(entries: impl Iterator<Item = (&'a Path, bool)>) -> Option<String> {
    let mut only: Option<String> = None;
    for (rel, dir) in entries {
        let mut parts = rel.iter();
        let top = parts.next()?.to_string_lossy();
        if parts.next().is_none() && !dir { return None; }
        match &only {
            Some(o) if o.to_lowercase() != top.to_lowercase() => return None,
            Some(_) => {}
            None => only = Some(top.into_owned()),
        }
    }
    only
}

pub fn password_text() -> &'static str {
    winy_common::t!("Архив защищён паролем, такие Winy Explorer пока не распаковывает.", "The archive is protected by a password. Winy Explorer cannot unpack those yet.", ja: "このアーカイブはパスワードで保護されています。Winy Explorer はまだ展開できません。", pt: "O arquivo está protegido por senha. O Winy Explorer ainda não consegue extraí-lo.", zh: "此压缩包有密码保护，Winy Explorer 暂时无法解压。", cs: "Archiv je chráněný heslem. Takové Winy Explorer zatím neumí rozbalit.", es: "El archivo está protegido con contraseña. Winy Explorer aún no puede extraerlo.", de: "Das Archiv ist mit einem Kennwort geschützt. Winy Explorer kann es noch nicht entpacken.", fr: "L’archive est protégée par un mot de passe. Winy Explorer ne sait pas encore l’extraire.", tr: "Arşiv parolayla korunuyor. Winy Explorer bunları henüz çıkaramıyor.", tw: "此壓縮檔有密碼保護，Winy Explorer 暫時無法解壓縮。", ko: "암호로 보호된 압축 파일입니다. Winy Explorer는 아직 풀 수 없습니다.", uk: "Архів захищено паролем, такі Winy Explorer поки не розпаковує.", id: "Arsip ini dikunci kata sandi. Winy Explorer belum bisa mengekstraknya.")
}

pub fn method_text(m: impl std::fmt::Display) -> String {
    winy_common::tf!("Метод сжатия {m} не поддерживается", "compression method {m} is not supported", zh: "不支持压缩方法 {m}", tw: "不支援壓縮方法 {m}", ja: "圧縮方式 {m} はサポートされていません", pt: "Método de compressão {m} não aceito", cs: "Metoda komprese {m} není podporována", es: "Método de compresión {m} no admitido", de: "Kompressionsmethode {m} wird nicht unterstützt", fr: "Méthode de compression {m} non prise en charge", tr: "{m} sıkıştırma yöntemi desteklenmiyor", ko: "압축 방식 {m}은 지원되지 않습니다", uk: "Метод стиснення {m} не підтримується", id: "metode kompresi {m} belum didukung")
}

struct Todo { name: String, rel: PathBuf, dir: bool, entry: Entry }

/// What is going to come out of a ZIP archive.
pub struct Plan { file: std::fs::File, mark: Option<String>, todo: Vec<Todo> }

/// `names`: only these files and folders of the archive ('/' separated), each under its own name, without the path above it.
/// Empty: all of it.
pub fn plan(archive: &Path, names: &[String]) -> Result<Plan, String> {
    let chosen: HashSet<&str> = names.iter().map(|s| s.trim_matches('/')).collect();
    let pick = |n: &str| -> Option<String> {
        if chosen.is_empty() { return Some(n.to_string()); }
        let n = n.replace('\\', "/");
        let n = n.trim_start_matches('/');
        let entry = n.trim_end_matches('/');
        // the entry itself or a folder above it was chosen: look up each of its prefixes
        let end = entry.match_indices('/').map(|(i, _)| i).chain([entry.len()]).find(|&end| chosen.contains(&entry[..end]))?;
        Some(n[entry[..end].rfind('/').map_or(0, |i| i + 1)..].to_string())
    };
    let mut file = fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut all = vec![];
    central_directory(&mut file, |name, e| all.push((name.into_owned(), e))).map_err(|e| e.to_string())?;
    let mut todo = vec![];
    for (name, entry) in all {
        let Some(rel) = pick(&name) else { continue };
        let Some(rel) = safe_path(Path::new(""), &rel)? else { continue };
        let dir = name.ends_with(['/', '\\']);
        if !dir && entry.flags & 1 != 0 { return Err(password_text().into()); }
        if !dir && !matches!(entry.method, 0 | 8) {
            return Err(format!("{name}: {}", method_text(entry.method)));
        }
        todo.push(Todo { name, rel, dir, entry });
    }
    Ok(Plan { file, mark: zone::of(archive), todo })
}

impl Plan {
    pub fn size(&self) -> u64 { self.todo.iter().fold(0, |n, t| n.saturating_add(t.entry.usize)) }

    pub fn only_folder(&self) -> Option<String> { only_folder(self.todo.iter().map(|t| (t.rel.as_path(), t.dir))) }

    /// Writes everything, with its stored times; stops at the first bad entry. `step` gets the bytes written each time (false = stop,
    /// "cancelled").
    pub fn run(mut self, tops: &mut Tops, mut step: impl FnMut(u64) -> bool) -> Result<(), String> {
        let f = &mut self.file;
        fs::create_dir_all(&tops.out).map_err(|e| e.to_string())?;
        let mut dirs = vec![];
        for Todo { name, rel, dir, entry: e } in self.todo {
            let path = tops.place(&rel, dir);
            let ctx = |x: io::Error| if x.kind() == io::ErrorKind::Interrupted { "cancelled".to_string() } else { format!("{name}: {x}") };
            if dir {
                fs::create_dir_all(&path).map_err(ctx)?;
                dirs.push((path, from_dos(e.time)));
                continue;
            }
            let lh = read_at(f, e.offset, 30).map_err(ctx)?;
            if u32_at(&lh, 0) != 0x0403_4b50 {
                return Err(format!("{name}: {}", winy_common::t!("Повреждён локальный заголовок", "broken local header", zh: "本地文件头已损坏", tw: "本機檔頭已損毀", ja: "ローカルヘッダーが破損しています", pt: "Cabeçalho local danificado", cs: "Poškozená místní hlavička", es: "Encabezado local dañado", de: "Lokaler Dateikopf beschädigt", fr: "En-tête local endommagé", tr: "Yerel başlık bozuk", ko: "로컬 헤더 손상", uk: "Пошкоджено локальний заголовок", id: "kepala lokal rusak")));
            }
            let data = e.offset + 30 + u16_at(&lh, 26) as u64 + u16_at(&lh, 28) as u64;
            f.seek(SeekFrom::Start(data)).map_err(ctx)?;
            if let Some(d) = path.parent() {
                fs::create_dir_all(d).map_err(ctx)?;
            }
            let path = unused(path);
            let mut w = BufWriter::with_capacity(1 << 20, create_new(&path).map_err(ctx)?);
            let src = io::BufReader::with_capacity(1 << 16, (&mut *f).take(e.csize));
            let (crc, size) = if e.method == 8 { inflate(src, &mut w, &mut step) } else { stored(src, &mut w, &mut step) }.map_err(ctx)?;
            let file = w.into_inner().map_err(|x| ctx(x.into_error()))?;
            if let Some(m) = &self.mark { zone::put(&path, m); } // before the time: this counts as writing the file
            if let Some(t) = from_dos(e.time) {
                let _ = file.set_modified(t);
            }
            drop(file);
            if crc != e.crc || size != e.usize {
                return Err(format!("{name}: {}", winy_common::t!("Данные повреждены (не совпадает контрольная сумма или размер)", "the data is damaged (checksum or size differs)", zh: "数据已损坏（校验和或大小不符）", tw: "資料已損毀（總和檢查碼或大小不符）", ja: "データが破損しています（チェックサムまたはサイズが不一致）", pt: "Dados danificados (soma de verificação ou tamanho incorreto)", cs: "Poškozená data (nesouhlasí kontrolní součet nebo velikost)", es: "Datos dañados (suma de comprobación o tamaño distinto)", de: "Daten beschädigt (Prüfsumme oder Größe weicht ab)", fr: "Données endommagées (somme de contrôle ou taille incorrecte)", tr: "Veri bozuk (sağlama toplamı veya boyut farklı)", ko: "데이터 손상(체크섬 또는 크기 불일치)", uk: "Дані пошкоджено (контрольна сума або розмір не збігається)", id: "datanya rusak (checksum atau ukuran berbeda)")));
            }
        }
        for (p, t) in dirs.into_iter().rev().filter_map(|(p, t)| Some((p, t?))) {
            set_mtime(&p, t); // last and deepest first: writing into a folder changes its time
        }
        Ok(())
    }
}

/// A file that is not there yet: never one that somebody put there meanwhile.
pub fn create_new(path: &Path) -> io::Result<std::fs::File> {
    fs::OpenOptions::new().write(true).create_new(true).open(fs::exact(path))
}

fn stored(mut src: impl Read, out: &mut impl Write, step: &mut impl FnMut(u64) -> bool) -> io::Result<(u32, u64)> {
    let (mut crc, mut n, mut buf) = (0u32, 0u64, vec![0u8; 1 << 16]);
    loop {
        let k = src.read(&mut buf)?;
        if k == 0 { return Ok((crc, n)); }
        crc = crc32(crc, &buf[..k]);
        n += k as u64;
        out.write_all(&buf[..k])?;
        if !step(k as u64) { return Err(io::ErrorKind::Interrupted.into()); }
    }
}

/// Unpacks the archive into `out`. `total` is told the unpacked size of everything up front; `step` as in `Plan::run`.
#[cfg(test)]
pub fn extract(archive: &Path, out: &Path, total: impl FnOnce(u64), step: impl FnMut(u64) -> bool) -> Result<(), String> {
    let p = plan(archive, &[])?;
    total(p.size());
    p.run(&mut Tops::new(out), step)
}

/// Takes a few things out of an archive that is browsed like a folder, see `plan`.
pub fn extract_some(archive: &Path, names: &[String], out: &Path) -> Result<(), String> {
    plan(archive, names)?.run(&mut Tops::new(out), |_| true)
}
