use super::*; use super::inflate::bad; use super::write::{U32_MAX, from_dos}; use std::{fs, io::{self, Read, Seek, SeekFrom}, path::{Component, Path, PathBuf}, time::{UNIX_EPOCH}};
// ---------- ZIP container: reading ----------

use std::borrow::Cow;

pub(super) struct Entry {
    pub(super) time: (u16, u16),
    pub(super) method: u16,
    pub(super) flags: u16,
    pub(super) crc: u32,
    pub(super) csize: u64,
    pub(super) usize: u64,
    pub(super) offset: u64,
}

pub(super) fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
pub(super) fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn u64_at(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().unwrap())
}

pub(super) fn read_at<F: Read + Seek>(f: &mut F, pos: u64, n: usize) -> io::Result<Vec<u8>> {
    f.seek(SeekFrom::Start(pos))?;
    let mut v = vec![0; n];
    f.read_exact(&mut v)?;
    Ok(v)
}

// Browsing can borrow UTF-8 names directly from the directory buffer. Only extraction
// needs to keep every entry after the directory has been validated.
pub(super) fn central_directory<F: Read + Seek>(f: &mut F, mut visit: impl FnMut(Cow<'_, str>, Entry)) -> io::Result<()> {
    #[cfg(windows)]
    let code_page = unsafe { windows_sys::Win32::Globalization::GetACP() };
    #[cfg(not(windows))]
    let code_page = 0;
    let end = f.seek(SeekFrom::End(0))?;
    let tail_len = end.min(22 + 65535);
    let tail = read_at(f, end - tail_len, tail_len as usize)?;
    let at = (0..tail.len().saturating_sub(21)).rev().find(|&i| u32_at(&tail, i) == 0x0605_4b50).ok_or_else(|| bad(winy_common::t!("Это не ZIP-архив", "not a ZIP archive", zh: "文件不是 ZIP 压缩包", tw: "檔案不是 ZIP 壓縮檔", ja: "ZIP ファイルではありません", pt: "Não é um arquivo ZIP", cs: "Nejde o archiv ZIP", es: "No es un archivo ZIP", de: "Kein ZIP-Archiv", fr: "Ce fichier n’est pas une archive ZIP", tr: "ZIP arşivi değil", ko: "ZIP 파일이 아닙니다", uk: "Це не ZIP-архів", id: "bukan arsip ZIP")))?;
    let eocd = end - tail_len + at as u64;
    let (mut count, mut size, mut start) = (u16_at(&tail, at + 10) as u64, u32_at(&tail, at + 12) as u64, u32_at(&tail, at + 16) as u64);
    if (count == 0xFFFF || size == U32_MAX || start == U32_MAX) && eocd >= 20 {
        let loc = read_at(f, eocd - 20, 20)?;
        if u32_at(&loc, 0) == 0x0706_4b50 {
            let z = read_at(f, u64_at(&loc, 8), 56)?;
            if u32_at(&z, 0) != 0x0606_4b50 {
                return Err(bad(winy_common::t!("Каталог ZIP64 повреждён", "broken ZIP64 directory", zh: "ZIP64 目录已损坏", tw: "ZIP64 目錄已損毀", ja: "ZIP64 ディレクトリが破損しています", pt: "Diretório ZIP64 danificado", cs: "Poškozený adresář ZIP64", es: "Directorio ZIP64 dañado", de: "ZIP64-Verzeichnis beschädigt", fr: "Répertoire ZIP64 endommagé", tr: "ZIP64 dizini bozuk", ko: "ZIP64 디렉터리 손상", uk: "Каталог ZIP64 пошкоджено", id: "direktori ZIP64 rusak")));
            }
            (count, size, start) = (u64_at(&z, 32), u64_at(&z, 40), u64_at(&z, 48));
        }
    }
    if size > 1 << 30 {
        return Err(bad(winy_common::t!("Центральный каталог слишком велик", "central directory is too big", zh: "压缩包中央目录过大", tw: "壓縮檔中央目錄過大", ja: "中央ディレクトリが大きすぎます", pt: "Diretório central muito grande", cs: "Příliš velký centrální adresář", es: "Directorio central demasiado grande", de: "Zentrales Verzeichnis zu groß", fr: "Répertoire central trop volumineux", tr: "Merkez dizin çok büyük", ko: "중앙 디렉터리가 너무 큽니다", uk: "Центральний каталог завеликий", id: "direktori pusat terlalu besar")));
    }
    let cd = read_at(f, start, size as usize)?;
    let mut i = 0usize;
    for _ in 0..count {
        if i + 46 > cd.len() || u32_at(&cd, i) != 0x0201_4b50 {
            return Err(bad(winy_common::t!("Повреждён центральный каталог", "broken central directory", zh: "压缩包中央目录已损坏", tw: "壓縮檔中央目錄已損毀", ja: "中央ディレクトリが破損しています", pt: "Diretório central danificado", cs: "Poškozený centrální adresář", es: "Directorio central dañado", de: "Zentrales Verzeichnis beschädigt", fr: "Répertoire central endommagé", tr: "Merkez dizin bozuk", ko: "중앙 디렉터리 손상", uk: "Центральний каталог пошкоджено", id: "direktori pusat rusak")));
        }
        let (flags, method) = (u16_at(&cd, i + 8), u16_at(&cd, i + 10));
        let (nl, el, cl) = (u16_at(&cd, i + 28) as usize, u16_at(&cd, i + 30) as usize, u16_at(&cd, i + 32) as usize);
        if i + 46 + nl + el + cl > cd.len() {
            return Err(bad(winy_common::t!("Повреждён центральный каталог", "broken central directory", zh: "压缩包中央目录已损坏", tw: "壓縮檔中央目錄已損毀", ja: "中央ディレクトリが破損しています", pt: "Diretório central danificado", cs: "Poškozený centrální adresář", es: "Directorio central dañado", de: "Zentrales Verzeichnis beschädigt", fr: "Répertoire central endommagé", tr: "Merkez dizin bozuk", ko: "중앙 디렉터리 손상", uk: "Центральний каталог пошкоджено", id: "direktori pusat rusak")));
        }
        let mut e = Entry {
            time: (u16_at(&cd, i + 12), u16_at(&cd, i + 14)),
            method,
            flags,
            crc: u32_at(&cd, i + 16),
            csize: u32_at(&cd, i + 20) as u64,
            usize: u32_at(&cd, i + 24) as u64,
            offset: u32_at(&cd, i + 42) as u64,
        };
        let mut x = &cd[i + 46 + nl..i + 46 + nl + el];
        while x.len() >= 4 {
            let (id, sz) = (u16_at(x, 0), u16_at(x, 2) as usize);
            if x.len() < 4 + sz {
                break;
            }
            if id == 1 {
                let mut f = &x[4..4 + sz];
                for field in [&mut e.usize, &mut e.csize, &mut e.offset] {
                    if *field == U32_MAX && f.len() >= 8 {
                        *field = u64_at(f, 0);
                        f = &f[8..];
                    }
                }
            }
            x = &x[4 + sz..];
        }
        visit(decode_name(&cd[i + 46..i + 46 + nl], flags, code_page), e);
        i += 46 + nl + el + cl;
    }
    Ok(())
}

pub(super) const CP437_HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

/// Preserve UTF-8 first. Chinese Windows tools can write unflagged CP936 names;
/// try it strictly only on a CP936 system, then retain the ZIP CP437 fallback.
pub(super) fn decode_name(b: &[u8], flags: u16, code_page: u32) -> Cow<'_, str> {
    #[cfg(not(windows))]
    let _ = code_page;
    match std::str::from_utf8(b) {
        Ok(s) => Cow::Borrowed(s),
        Err(_) if flags & 0x800 != 0 => String::from_utf8_lossy(b),
        Err(_) => {
            #[cfg(windows)]
            if code_page == 936 {
                use windows_sys::Win32::Globalization::{MB_ERR_INVALID_CHARS, MultiByteToWideChar};
                // Each input byte contributes at most one UTF-16 unit in CP936.
                let mut wide = vec![0u16; b.len()];
                if let Ok(len) = i32::try_from(b.len()) {
                    let written = unsafe { MultiByteToWideChar(code_page, MB_ERR_INVALID_CHARS, b.as_ptr(), len, wide.as_mut_ptr(), len) };
                    if written > 0 {
                        if let Ok(name) = String::from_utf16(&wide[..written as usize]) {
                            return Cow::Owned(name);
                        }
                    }
                }
            }
            let high: Vec<char> = CP437_HIGH.chars().collect();
            Cow::Owned(b.iter().map(|&c| if c < 0x80 { c as char } else { high[c as usize - 0x80] }).collect())
        }
    }
}

/// The path of an entry under `out`, or None for one that would land outside it (zip-slip) or has no name.
pub fn safe_path(out: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    let mut p = out.to_path_buf();
    let mut any = false;
    for c in name.replace('\\', "/").split('/') {
        match c {
            "" | "." => continue,
            ".." => return Err(format!("{name}: {}", winy_common::t!("Имя ведёт за пределы папки", "the name leads out of the folder", zh: "路径超出目标文件夹", tw: "路徑超出目的資料夾", ja: "パスが展開先の外を指しています", pt: "Caminho fora da pasta de destino", cs: "Cesta vede mimo cílovou složku", es: "La ruta sale de la carpeta de destino", de: "Pfad außerhalb des Zielordners", fr: "Chemin hors du dossier cible", tr: "Yol hedef klasörün dışında", ko: "대상 폴더를 벗어난 경로", uk: "Шлях виходить за межі теки", id: "namanya mengarah ke luar folder"))),
            _ if !matches!(Path::new(&plain_name(c)).components().collect::<Vec<_>>()[..], [Component::Normal(_)]) => return Err(format!("{name}: {}", winy_common::t!("Неверное имя", "bad name", zh: "文件名无效", tw: "檔名無效", ja: "ファイル名が無効です", pt: "Nome inválido", cs: "Neplatný název", es: "Nombre no válido", de: "Ungültiger Name", fr: "Nom invalide", tr: "Geçersiz ad", ko: "잘못된 이름", uk: "Хибне ім’я", id: "nama tidak benar"))),
            _ => {
                p.push(plain_name(c));
                any = true;
            }
        }
    }
    Ok(any.then_some(p))
}

/// One row of an archive browsed like a folder.
pub struct Item {
    pub name: String,
    pub dir: bool,
    pub size: u64,
    pub time: (u16, u16),
}

/// What is directly inside the folder `inner` ('/' separated, "" = the top) of the archive. Folders that exist only as a part
/// of a file's path are listed too.
pub fn list_dir(archive: &Path, inner: &str) -> Result<Vec<Item>, String> {
    let mut f = fs::File::open(archive).map_err(|e| e.to_string())?;
    let prefix = if inner.is_empty() { String::new() } else { format!("{}/", inner.trim_matches('/')) };
    let mut rows = std::collections::BTreeMap::<String, _>::new();
    central_directory(&mut f, |name, e| {
        let normalized;
        let name = if name.contains('\\') {
            normalized = name.replace('\\', "/");
            normalized.as_str()
        } else { name.as_ref() };
        let Some(rest) = name.trim_start_matches('/').strip_prefix(&prefix) else { return };
        let mut parts = rest.splitn(2, '/');
        let Some(first) = parts.next().filter(|n| !n.is_empty()) else { return };
        let (dir, size, time) = match rows.get_mut(first) {
            Some(row) => row,
            None => rows.entry(first.to_owned()).or_insert((false, 0, (0, 0x21))),
        };
        if let Some(s) = parts.next() {
            *dir = true;
            if s.trim_end_matches('/').is_empty() { *time = e.time; }
        } else {
            *size = e.usize;
            *time = e.time;
        }
    }).map_err(|e| e.to_string())?;
    Ok(rows.into_iter().map(|(name, (dir, size, time))| Item { name, dir, size, time }).collect())
}

/// `C:\a\b.zip\x\y` -> (`C:\a\b.zip`, "x/y"): a path that goes into a .zip FILE (so it is no real folder path). The
/// archive itself gives ("", ...).
pub fn split_zip(p: &Path) -> Option<(PathBuf, String)> {
    let anc: Vec<&Path> = p.ancestors().collect();
    let a = anc.iter().rev().find(|a| a.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) && a.is_file())?;
    let inner = p.strip_prefix(a).ok()?.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
    Some((a.to_path_buf(), inner))
}

/// A DOS time as FILETIME ticks (what the file list sorts and shows); 0 for none.
pub fn dos_to_filetime(t: (u16, u16)) -> u64 {
    from_dos(t).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() * 10_000_000 + 116_444_736_000_000_000)
}
