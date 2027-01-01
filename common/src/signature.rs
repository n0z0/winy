//! Who signed a file, checked offline: a signature inside the file or in one of Windows' catalogs, where most of its own files are
//! signed. The name comes from the certificate, not from the file's own "Company" text, which anyone can write.
use crate::t;
use std::{fs::File, io::Seek, os::windows::io::AsRawHandle, ptr::{null, null_mut}};
use windows_sys::Win32::Security::{
    Cryptography::{Catalog::*, CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW},
    WinTrust::*,
};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Trust {
    /// Valid; the signer's name.
    Signed(String),
    Unsigned,
    /// Signed, but not for what the file holds now: it was changed afterwards, or the signature was copied from another program.
    /// PowerShell calls this HashMismatch.
    Mismatch,
    /// Signed, but Windows does not trust the signature: unknown signer, expired, malformed.
    Invalid,
    Missing,
    /// No right to read it.
    Unknown,
}

impl Trust {
    pub fn text(&self) -> String {
        match self {
            Trust::Signed(name) => name.clone(),
            Trust::Unsigned => t!("Без подписи", "Not signed", ja: "署名なし", pt: "Sem assinatura", zh: "未签名", es: "Sin firma", de: "Nicht signiert", fr: "Non signé", tr: "İmzasız", tw: "未簽署", ko: "서명 없음", uk: "Без підпису", id: "Tidak ditandatangani").into(),
            Trust::Mismatch => t!("Подпись не подходит к файлу", "The signature does not match the file", ja: "署名がファイルと一致しません", pt: "A assinatura não corresponde ao arquivo", zh: "签名与文件不符", es: "La firma no corresponde al archivo", de: "Signatur passt nicht zur Datei", fr: "La signature ne correspond pas au fichier", tr: "İmza dosyayla eşleşmiyor", tw: "簽章與檔案不符", ko: "서명이 파일과 맞지 않음", uk: "Підпис не відповідає файлу", id: "Tanda tangannya tidak cocok dengan berkasnya").into(),
            Trust::Invalid => t!("Подпись неверна", "The signature is not valid", ja: "署名が無効です", pt: "Assinatura inválida", zh: "签名无效", es: "Firma no válida", de: "Signatur ungültig", fr: "Signature non valide", tr: "İmza geçersiz", tw: "簽章無效", ko: "서명이 잘못됨", uk: "Підпис недійсний", id: "Tanda tangannya tidak sah").into(),
            Trust::Missing => t!("Файла нет", "The file is gone", ja: "ファイルがありません", pt: "O arquivo não existe", zh: "文件不存在", es: "El archivo no existe", de: "Datei fehlt", fr: "Le fichier n’existe plus", tr: "Dosya yok", tw: "檔案不存在", ko: "파일 없음", uk: "Файлу немає", id: "Berkasnya sudah tidak ada").into(),
            Trust::Unknown => t!("Проверить не удалось", "Could not be checked", ja: "確認できませんでした", pt: "Não foi possível verificar", zh: "无法检查", es: "No se pudo comprobar", de: "Nicht prüfbar", fr: "Vérification impossible", tr: "Denetlenemedi", tw: "無法檢查", ko: "확인할 수 없음", uk: "Не вдалося перевірити", id: "Tidak bisa diperiksa").into(),
        }
    }

    /// For a file: `+` and the signer's name, or one word.
    pub fn code(&self) -> String {
        match self {
            Trust::Signed(name) => format!("+{name}"),
            Trust::Unsigned => "unsigned".into(),
            Trust::Mismatch => "mismatch".into(),
            Trust::Invalid => "invalid".into(),
            Trust::Missing => "missing".into(),
            Trust::Unknown => "unknown".into(),
        }
    }

    pub fn from_code(code: &str) -> Trust {
        match code {
            "unsigned" => Trust::Unsigned,
            "mismatch" => Trust::Mismatch,
            "invalid" => Trust::Invalid,
            "missing" => Trust::Missing,
            _ => code.strip_prefix('+').map_or(Trust::Unknown, |n| Trust::Signed(n.into())),
        }
    }
}

const NO_SIGNATURE: u32 = 0x800B_0100;
const NO_FORMAT: u32 = 0x800B_0003;
const NO_PROVIDER: u32 = 0x800B_0001;
const BAD_DIGEST: u32 = 0x8009_6010;
const BAD_MESSAGE: u32 = 0x8009_200D;
const FILE_ERROR: u32 = 0x8009_2003;

/// What an answer of WinVerifyTrust means. 0x80096011 (malformed) is no mismatch: untouched files get that too.
fn trust(rc: u32, name: String) -> Trust {
    match rc {
        0 => Trust::Signed(name),
        NO_SIGNATURE | NO_FORMAT | NO_PROVIDER => Trust::Unsigned,
        BAD_DIGEST | BAD_MESSAGE => Trust::Mismatch,
        FILE_ERROR => Trust::Unknown,
        _ if rc >> 16 == 0x8007 => Trust::Unknown, // an error of Windows, such as a file that is in use: no word about a signature
        _ => Trust::Invalid,
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// WinVerifyTrust on `data`: its answer and, when valid, the signer's name.
unsafe fn verify(data: &mut WINTRUST_DATA) -> (u32, String) {
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let no_window = -1isize as _;
    data.cbStruct = size_of::<WINTRUST_DATA>() as u32;
    data.dwUIChoice = WTD_UI_NONE;
    data.fdwRevocationChecks = WTD_REVOKE_NONE;
    data.dwStateAction = WTD_STATEACTION_VERIFY;
    data.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE; // nothing goes to the network
    unsafe {
        let rc = WinVerifyTrust(no_window, &mut action, (data as *mut WINTRUST_DATA).cast()) as u32;
        let name = if rc == 0 { signer(data.hWVTStateData) } else { String::new() };
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(no_window, &mut action, (data as *mut WINTRUST_DATA).cast());
        (rc, name)
    }
}

unsafe fn signer(state: windows_sys::Win32::Foundation::HANDLE) -> String {
    unsafe {
        let prov = WTHelperProvDataFromStateData(state);
        if prov.is_null() {
            return String::new();
        }
        let sgnr = WTHelperGetProvSignerFromChain(prov, 0, 0, 0);
        if sgnr.is_null() {
            return String::new();
        }
        let cert = WTHelperGetProvCertFromChain(sgnr, 0);
        if cert.is_null() {
            return String::new();
        }
        let mut b = [0u16; 256];
        let n = CertGetNameStringW((*cert).pCert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, null(), b.as_mut_ptr(), b.len() as u32) as usize;
        String::from_utf16_lossy(&b[..n.saturating_sub(1)])
    }
}

/// Looks the file up in Windows' catalogs by its hash.
unsafe fn catalog(mut file: &File, path: &[u16], algorithm: &str) -> Option<(u32, String)> {
    file.rewind().ok()?; // somebody has read it
    let alg = wide(algorithm);
    unsafe {
        let mut admin = 0isize;
        if CryptCATAdminAcquireContext2(&mut admin, null(), alg.as_ptr(), null(), 0) == 0 {
            return None;
        }
        let (mut hash, mut n) = ([0u8; 64], 64u32);
        let mut out = None;
        if CryptCATAdminCalcHashFromFileHandle2(admin, file.as_raw_handle() as _, &mut n, hash.as_mut_ptr(), 0) != 0 {
            let cat = CryptCATAdminEnumCatalogFromHash(admin, hash.as_ptr(), n, 0, null_mut());
            if cat != 0 {
                let mut info = CATALOG_INFO { cbStruct: size_of::<CATALOG_INFO>() as u32, ..Default::default() };
                if CryptCATCatalogInfoFromContext(cat, &mut info, 0) != 0 {
                    let tag = wide(&hash[..n as usize].iter().map(|b| format!("{b:02X}")).collect::<String>());
                    let mut c = WINTRUST_CATALOG_INFO {
                        cbStruct: size_of::<WINTRUST_CATALOG_INFO>() as u32,
                        pcwszCatalogFilePath: info.wszCatalogFile.as_ptr(),
                        pcwszMemberTag: tag.as_ptr(),
                        pcwszMemberFilePath: path.as_ptr(),
                        hMemberFile: file.as_raw_handle() as _,
                        pbCalculatedFileHash: hash.as_mut_ptr(),
                        cbCalculatedFileHash: n,
                        hCatAdmin: admin,
                        ..Default::default()
                    };
                    let mut data = WINTRUST_DATA { dwUnionChoice: WTD_CHOICE_CATALOG, ..Default::default() };
                    data.Anonymous.pCatalog = &mut c;
                    out = Some(verify(&mut data));
                }
                CryptCATAdminReleaseCatalogContext(admin, cat, 0);
            }
        }
        CryptCATAdminReleaseContext(admin, 0);
        out
    }
}

/// The signature inside the file. Windows gets the open file, so that it looks at the same one as we do.
fn embedded(file: &File, path: &[u16]) -> Trust {
    let mut info = WINTRUST_FILE_INFO { cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: path.as_ptr(), hFile: file.as_raw_handle() as _, pgKnownSubject: null_mut() };
    let mut data = WINTRUST_DATA { dwUnionChoice: WTD_CHOICE_FILE, ..Default::default() };
    data.Anonymous.pFile = &mut info;
    let (rc, name) = unsafe { verify(&mut data) };
    trust(rc, name)
}

/// What Windows' catalogs say about the file as it is now.
fn listed(file: &File, path: &[u16]) -> Option<Trust> {
    let (rc, name) = ["SHA256", "SHA1"].into_iter().find_map(|a| unsafe { catalog(file, path, a) })?;
    Some(match trust(rc, name) {
        Trust::Mismatch => Trust::Invalid, // it was found by its hash: what is broken is the catalog
        t => t,
    })
}

/// Reads the whole file: call it in a background thread.
pub fn check(path: &str) -> Trust {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Trust::Missing,
        Err(_) => return Trust::Unknown,
    };
    let w = wide(path);
    match embedded(&file, &w) {
        Trust::Unsigned => listed(&file, &w).unwrap_or(Trust::Unsigned),
        Trust::Mismatch => listed(&file, &w).filter(|t| matches!(t, Trust::Signed(_))).unwrap_or(Trust::Mismatch),
        t => t,
    }
}

/// Whether the signature inside a file does not fit it; None: Windows could not tell. Cheaper than `check`: no catalog is asked about
/// a file without a signature.
pub fn mismatch(path: &str) -> Option<bool> {
    let file = File::open(path).ok()?;
    let w = wide(path);
    match embedded(&file, &w) {
        Trust::Unknown => None,
        Trust::Mismatch => Some(!matches!(listed(&file, &w), Some(Trust::Signed(_)))),
        _ => Some(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_files_are_signed_in_a_catalog_and_our_test_is_not_signed() {
        let win = std::env::var("SystemRoot").unwrap();
        for f in ["cmd.exe", "svchost.exe"] {
            let got = check(&format!(r"{win}\System32\{f}"));
            assert!(matches!(&got, Trust::Signed(n) if n.starts_with("Microsoft ")), "{f}: {got:?}");
        }
        assert_eq!(check(&std::env::current_exe().unwrap().to_string_lossy()), Trust::Unsigned);
        assert_eq!(check(r"C:\no\such\file.exe"), Trust::Missing);
    }

    #[test]
    fn a_code_reads_back_as_the_same() {
        for t in [Trust::Signed("NVIDIA Corporation".into()), Trust::Unsigned, Trust::Mismatch, Trust::Invalid, Trust::Missing, Trust::Unknown] {
            assert_eq!(Trust::from_code(&t.code()), t);
        }
    }

    #[test]
    fn only_a_file_that_is_not_the_signed_one_is_a_mismatch() {
        for rc in [0x8009_6010, 0x8009_200D] {
            assert_eq!(trust(rc, String::new()), Trust::Mismatch);
        }
        for rc in [0x8009_6011, 0x800B_0109, 0x800B_0101, 0x8009_6005] {
            assert_eq!(trust(rc, String::new()), Trust::Invalid, "{rc:x}: malformed, unknown maker, expired");
        }
        for rc in [0x8007_0020, 0x8007_03EE, 0x8009_2003] {
            assert_eq!(trust(rc, String::new()), Trust::Unknown, "{rc:x}: in use, empty, not readable");
        }
        for rc in [NO_SIGNATURE, NO_FORMAT, NO_PROVIDER] {
            assert_eq!(trust(rc, String::new()), Trust::Unsigned);
        }
    }

    /// Where the header of a program says where its certificates are, and what it says: (place, start, length).
    fn certificates(pe: &[u8]) -> (usize, usize, usize) {
        let n = |i: usize| u32::from_le_bytes(pe[i..i + 4].try_into().unwrap()) as usize;
        let optional = n(0x3c) + 24;
        let at = optional + if pe[optional..optional + 2] == [0x0b, 0x02] { 112 } else { 96 } + 4 * 8;
        (at, n(at), n(at + 4))
    }

    #[test]
    fn a_changed_file_and_a_copied_certificate_are_found() {
        let win = std::env::var("SystemRoot").unwrap();
        let inside = [r"explorer.exe", r"System32\ntdll.dll", r"System32\kernel32.dll", r"System32\winload.exe"].map(|f| format!(r"{win}\{f}"));
        let Some(signed) = inside.iter().filter_map(|f| std::fs::read(f).ok()).find(|b| certificates(b).2 > 0) else { panic!("no file with a signature inside") };
        let dir = std::env::temp_dir().join(format!("winy-signature-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ask = |name: &str, bytes: &[u8]| {
            let p = dir.join(name);
            std::fs::write(&p, bytes).unwrap();
            let p = p.to_string_lossy().into_owned();
            (check(&p), mismatch(&p))
        };
        let (_, from, size) = certificates(&signed);
        assert!(matches!(ask("same.exe", &signed), (Trust::Signed(_), Some(false))));
        let mut changed = signed.clone();
        changed[0x50] ^= 1; // the text "This program cannot be run in DOS mode"
        assert_eq!(ask("changed.exe", &changed), (Trust::Mismatch, Some(true)));
        // the certificates of that file on a program that has none: the trick of malware
        let mut own = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        let (at, ..) = certificates(&own);
        own.resize(own.len().next_multiple_of(8), 0);
        let end = own.len() as u32;
        own[at..at + 4].copy_from_slice(&end.to_le_bytes());
        own[at + 4..at + 8].copy_from_slice(&(size as u32).to_le_bytes());
        own.extend(&signed[from..from + size]);
        assert_eq!(ask("copied.exe", &own), (Trust::Mismatch, Some(true)));
        let mut cmd = std::fs::read(format!(r"{win}\System32\cmd.exe")).unwrap();
        cmd[0x50] ^= 1;
        if certificates(&cmd).2 == 0 {
            assert_eq!(ask("cmd.exe", &cmd), (Trust::Unsigned, Some(false)), "signed in a catalog: changed, it is only without a signature");
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
