//! Start entries whose file does not match its own signature: which files are asked, how a hit is remembered, how it is said. Pure.
//! A copied certificate is a known trick; patched programs and damaged downloads look the same, so nothing here calls it malware.
use super::{Entry, fold};
use crate::{inside::inside, t};
use std::collections::HashSet;

/// Outside Windows and Program Files (`dirs`, the Windows folder first), where nobody needs to be an administrator to put a file.
/// Only on a drive letter: reading a file on a server would sign in there.
pub fn asked(file: &str, dirs: &[String]) -> bool {
    let b = file.trim_start_matches(r"\\?\").as_bytes();
    let drive = b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/');
    let temp = dirs.first().is_some_and(|w| inside(file, &format!(r"{w}\Temp")));
    drive && !file.contains('%') && (temp || !dirs.iter().any(|d| inside(file, d)))
}

/// A hit is told once per file. Version numbers in the path do not count: a patched program would be told after every update.
pub fn key(file: &str) -> String {
    fold(file)
}

/// A file that fitted is not read again until its size or time changes.
pub fn stamp(file: &str, size: u64, time: u64) -> String {
    format!("{}|{size}|{time}", file.to_lowercase())
}

/// One entry per file, the one that says most: administrator rights first, then the shortest interval.
pub fn per_file(mut hits: Vec<Entry>) -> Vec<Entry> {
    hits.sort_by_key(|e| (!e.start.admin, if e.start.every == 0 { u32::MAX } else { e.start.every }));
    let mut seen = HashSet::new();
    hits.retain(|e| seen.insert(key(&e.file)));
    hits
}

pub fn head() -> &'static str {
    t!("Запускается само, но подпись не подходит к файлу", "Starts by itself, but its signature does not match the file", ja: "自動で起動しますが、署名がファイルと一致しません", pt: "Inicia sozinho, mas a assinatura não corresponde ao arquivo", zh: "会自行启动，但签名与文件不符", es: "Se inicia solo, pero la firma no corresponde al archivo", de: "Startet von selbst, aber die Signatur passt nicht zur Datei", fr: "Démarre tout seul, mais la signature ne correspond pas au fichier", tr: "Kendiliğinden başlıyor, ancak imzası dosyayla eşleşmiyor", tw: "會自行啟動，但簽章與檔案不符", ko: "스스로 시작되지만 서명이 파일과 맞지 않습니다", uk: "Запускається саме, але підпис не відповідає файлу", id: "Berjalan sendiri, tetapi tanda tangannya tidak cocok dengan berkasnya")
}

pub fn why() -> [&'static str; 2] {
    [
        t!("Файл изменили после подписи, или на нём подпись другой программы", "The file was changed after it was signed, or it carries the signature of another program", ja: "署名後にファイルが変更されたか、別のプログラムの署名が付いています", pt: "O arquivo foi alterado depois de assinado ou leva a assinatura de outro programa", zh: "文件在签名后被更改，或带有其他程序的签名", es: "El archivo se modificó después de firmarlo o lleva la firma de otro programa", de: "Die Datei wurde nach dem Signieren geändert oder trägt die Signatur eines anderen Programms", fr: "Le fichier a été modifié après sa signature ou porte la signature d’un autre programme", tr: "Dosya imzalandıktan sonra değiştirilmiş ya da başka bir programın imzasını taşıyor", tw: "檔案在簽署後被更改，或帶有其他程式的簽章", ko: "서명 후 파일이 변경되었거나 다른 프로그램의 서명이 붙어 있습니다", uk: "Файл змінили після підписання, або на ньому підпис іншої програми", id: "Berkasnya diubah setelah ditandatangani, atau memakai tanda tangan program lain"),
        t!("Так бывает у изменённых программ и повреждённых загрузок, но и у вредоносных программ", "Patched programs and damaged downloads look the same, and so does malware", ja: "改造されたプログラムや破損したダウンロードでも、マルウェアでも起こります", pt: "Acontece com programas modificados e downloads corrompidos, mas também com malware", zh: "修改过的程序和损坏的下载会这样，恶意软件也会这样", es: "Ocurre con programas modificados y descargas dañadas, pero también con malware", de: "Das kommt bei veränderten Programmen und beschädigten Downloads vor, aber auch bei Schadsoftware", fr: "Programme modifié, téléchargement abîmé ou logiciel malveillant : les trois se ressemblent ici", tr: "Değiştirilmiş programlarda ve bozuk indirmelerde olur, zararlı yazılımlarda da", tw: "修改過的程式和損壞的下載會這樣，惡意軟體也會這樣", ko: "수정된 프로그램이나 손상된 다운로드에서도, 악성 코드에서도 나타납니다", uk: "Таке буває зі зміненими програмами й пошкодженими завантаженнями, але й зі шкідливими програмами", id: "Ini terjadi pada program yang dimodifikasi dan unduhan yang rusak, tetapi juga pada malware"),
    ]
}

#[cfg(test)]
mod tests {
    use super::{super::{Source, Start}, *};

    #[test]
    fn only_places_that_anybody_can_write_to_are_asked() {
        let dirs: Vec<String> = [r"C:\Windows", r"C:\Program Files", r"C:\Program Files (x86)"].map(String::from).into();
        for f in [r"C:\Users\u\AppData\Roaming\Up\up.exe", r"C:\Windows2\a.exe", r"C:\Windows\Temp\a.exe", r"D:\a.exe", r"C:\Program Files\..\Users\a.exe", r"\\?\C:\ProgramData\a.exe", "C:/Users/a.exe"] {
            assert!(asked(f, &dirs), "{f}");
        }
        for f in [r"C:\Windows\System32\a.exe", r"c:\program files\A\a.exe", r"C:\Program Files (x86)\a.exe", r"\\server\share\a.exe", r"\\?\UNC\server\a.exe", r"%nope%\a.exe", r"C:\%nope%\a.exe", "", "a.exe"] {
            assert!(!asked(f, &dirs), "{f}");
        }
    }

    #[test]
    fn a_file_is_told_once_with_what_says_most() {
        let e = |name: &str, file: &str, every, admin| Entry { source: Source::Timed, name: name.into(), command: file.into(), file: file.into(), last: String::new(), start: Start { every, admin } };
        let got = per_file(vec![e("a", r"C:\x\1.2\up.exe", 0, false), e("b", r"C:\X\1.3\up.exe", 60, true), e("c", r"C:\x\1.2\UP.exe", 3, true), e("d", r"C:\y.exe", 0, false)]);
        assert_eq!(got.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["c", "d"]);
        assert_eq!(key(r"C:\App\1.2.3\a.exe"), key(r"c:\app\1.2.40\A.exe"));
        assert_ne!(stamp(r"C:\a.exe", 5, 7), stamp(r"C:\a.exe", 5, 8));
    }
}
