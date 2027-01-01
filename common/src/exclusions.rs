//! What Microsoft Defender is told not to check, and which of it is dangerous: malware writes such an exclusion before it does
//! anything else, and it stays when the malware is gone. The rule is pure; `local` reads the registry, for administrators only.
use crate::{inside::inside, known, launch, reg, t, tf};

mod gone;

pub use gone::Gone;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum List {
    Path,
    /// Files that this program opens, not the program itself.
    Process,
    Extension,
}

/// The name here, Defender's own property, and its key in the registry.
const LISTS: [(List, &str, &str, &str); 3] = [
    (List::Path, "path", "ExclusionPath", "Paths"),
    (List::Process, "process", "ExclusionProcess", "Processes"),
    (List::Extension, "type", "ExclusionExtension", "Extensions"),
];

impl List {
    pub const ALL: [List; 3] = [List::Path, List::Process, List::Extension];

    fn row(self) -> &'static (List, &'static str, &'static str, &'static str) {
        &LISTS[self as usize]
    }

    pub fn code(self) -> &'static str {
        self.row().1
    }

    pub fn property(self) -> &'static str {
        self.row().2
    }

    pub fn from_code(code: &str) -> Option<List> {
        List::ALL.into_iter().find(|l| l.code() == code)
    }
}

/// The places, in small letters.
pub struct Places {
    windows: String,
    programs: [String; 2],
    data: String,
    users: String,
}

impl Places {
    pub fn here() -> Places {
        let low = |p: String| p.to_lowercase();
        Places { windows: low(launch::windows_dir()), programs: [low(launch::program_files_dir()), low(launch::program_files_x86_dir())], data: low(launch::program_data_dir()), users: low(launch::profiles_dir()) }
    }

    /// Too much to leave unchecked, themselves or a folder around them.
    fn wide(&self) -> [String; 8] {
        let [a, b] = &self.programs;
        let system = format!(r"{}\system32", self.windows);
        [self.windows.clone(), format!(r"{}\syswow64", self.windows), format!(r"{}\temp", self.windows), system, a.clone(), b.clone(), self.data.clone(), self.users.clone()]
    }

    /// Defender reads these names as the system account, not as the person.
    fn named(&self) -> [(&'static str, String); 10] {
        let drive = self.windows.get(..2).unwrap_or("c:").to_string();
        [("%systemdrive%", drive), ("%systemroot%", self.windows.clone()), ("%windir%", self.windows.clone()), ("%programfiles%", self.programs[0].clone()), ("%programfiles(x86)%", self.programs[1].clone()), ("%programdata%", self.data.clone()), ("%allusersprofile%", self.data.clone()), ("%temp%", format!(r"{}\temp", self.windows)), ("%tmp%", format!(r"{}\temp", self.windows)), ("%public%", format!(r"{}\public", self.users))]
    }
}

/// Programs of Windows that malware starts or hides in. No compilers or games: people leave those out on purpose.
const PROGRAMS: [&str; 21] = [
    "powershell.exe", "powershell_ise.exe", "pwsh.exe", "cmd.exe", "wscript.exe", "cscript.exe", "mshta.exe", "msbuild.exe", "rundll32.exe", "regsvr32.exe", "svchost.exe",
    "explorer.exe", "schtasks.exe", "wmic.exe", "bitsadmin.exe", "addinprocess.exe", "addinprocess32.exe", "regasm.exe", "regsvcs.exe", "installutil.exe", "applaunch.exe",
];
const TYPES: [&str; 11] = ["exe", "dll", "sys", "scr", "com", "bat", "cmd", "ps1", "vbs", "hta", "msi"];

/// One spelling: small letters, no end that means "and everything below", without the additions of Defender (`C:\x\:{ScanTrigger:OnAccess}`).
fn plain(value: &str, at: &Places) -> String {
    let mut s = value.trim().trim_matches('"').replace('/', "\\").to_lowercase();
    if let Some(i) = s.find(r"\:{") {
        s.truncate(i);
    }
    if let Some((name, dir)) = at.named().into_iter().find(|v| s.starts_with(v.0)) {
        s = format!("{dir}{}", &s[name.len()..]);
    }
    loop {
        let n = s.len();
        for end in [r"\", r"\*", r"\*.*"] {
            if let Some(t) = s.strip_suffix(end) {
                s = t.to_string();
            }
        }
        if s.len() == n {
            return s;
        }
    }
}

/// The parts of a profile where malware lives.
const PARTS: [&[&str]; 6] = [&[], &["appdata"], &["appdata", "local"], &["appdata", "locallow"], &["appdata", "roaming"], &["appdata", "local", "temp"]];

/// `*` and `?` in one part of a path.
fn fits(pattern: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (pattern.chars().collect(), text.chars().collect());
    let (mut i, mut j, mut star) = (0, 0, None);
    while j < t.len() {
        match (p.get(i), star) {
            (Some('*'), _) => {
                star = Some((i, j));
                i += 1;
            }
            (Some(&c), _) if c == '?' || c == t[j] => (i, j) = (i + 1, j + 1),
            (_, Some((s, k))) => {
                (i, j) = (s + 1, k + 1); // the last `*` takes one more
                star = Some((s, k + 1));
            }
            _ => return false,
        }
    }
    p[i..].iter().all(|&c| c == '*')
}

/// A `*` stands for one folder. The profile in the list has a name that nobody has, so that only a real `*` finds it: C:\*\Build
/// is somebody's folder for building, not a profile.
fn wide_pattern(p: &str, at: &Places) -> bool {
    let profiles = PARTS.iter().map(|part| [&[at.users.as_str(), "\u{1}winy"][..], *part].concat().join("\\"));
    let parts: Vec<&str> = p.split('\\').collect();
    at.wide().into_iter().chain(profiles).any(|dir| {
        let dir: Vec<&str> = dir.split('\\').collect();
        parts.len() <= dir.len() && parts.iter().zip(&dir).all(|(a, b)| fits(a, b))
    })
}

/// A whole drive, a folder of Windows or around one, or somebody's whole profile or the parts of it where malware lives.
fn wide(p: &str, at: &Places) -> bool {
    // every program in a folder is the folder
    let p = p.rsplit_once('\\').filter(|(dir, last)| dir.contains('\\') && last.strip_prefix("*.").is_some_and(|e| TYPES.contains(&e))).map_or(p, |x| x.0);
    if p.len() == 2 && p.ends_with(':') || p == "*" || !p.is_empty() && at.wide().iter().any(|inner| inside(inner, p)) {
        return true;
    }
    if p.contains(['*', '?']) && wide_pattern(p, at) {
        return true;
    }
    let Some(rest) = p.strip_prefix(at.users.as_str()).and_then(|r| r.strip_prefix('\\')) else { return false };
    let part: Vec<&str> = rest.split('\\').skip(1).collect();
    PARTS.iter().any(|known| known.len() == part.len() && part.iter().zip(*known).all(|(a, b)| fits(a, b)))
}

/// The name under which a dangerous one is remembered; None: nothing to say about it.
pub fn risk(list: List, value: &str, at: &Places) -> Option<String> {
    let p = plain(value, at);
    let (bad, name) = match list {
        List::Path => (wide(&p, at), p),
        List::Process => {
            let exe = p.rsplit('\\').next().unwrap_or("").to_string();
            // `C:\Dev\*.exe` is somebody's own folder: a name with a `*` counts alone or in the Windows folder
            let some = exe.contains(['*', '?']) && (exe == p || inside(&p, &at.windows)) && PROGRAMS.iter().any(|n| fits(&exe, n));
            if some { (true, p) } else if PROGRAMS.contains(&exe.as_str()) { (true, exe) } else { (wide(&p, at), p) }
        }
        List::Extension => {
            let e = p.trim_start_matches(['*', '.']).to_string();
            (TYPES.contains(&e.as_str()) || p == "*", e)
        }
    };
    bad.then(|| format!("{}|{name}", list.code()))
}

#[derive(Clone, PartialEq, Debug)]
pub struct Entry {
    pub list: List,
    /// As Defender has it: to take it out, it has to be said the same way.
    pub value: String,
    /// Set by a company: Windows would put it back.
    pub policy: bool,
}

const KEY: &str = r"HKLM\SOFTWARE\Microsoft\Windows Defender\Exclusions";
const POLICY: &str = r"HKLM\SOFTWARE\Policies\Microsoft\Windows Defender\Exclusions";

/// To wait for a change of them, with all below. The key for policies is often not there: the one above it is.
pub const WATCH: [&str; 2] = [KEY, r"HKLM\SOFTWARE\Policies\Microsoft"];

/// Whether `local` has all of Defender's own: false without administrator rights, or when Windows hides them from administrators.
pub fn readable() -> bool {
    LISTS.iter().all(|l| reg::exists(&format!(r"{KEY}\{}", l.3), None))
}

/// All of them. Empty also for a program without administrator rights: Windows does not show them to it.
pub fn local() -> Vec<Entry> {
    let read = |root: &str, policy| {
        LISTS.iter().flat_map(move |l| reg::values(&format!(r"{root}\{}", l.3)).into_iter().map(move |v| Entry { list: l.0, value: v.0, policy })).filter(|e| !e.value.is_empty()).collect::<Vec<_>>()
    };
    let mut all = read(POLICY, true);
    let own = read(KEY, false).into_iter().filter(|e| !all.iter().any(|p| p.list == e.list && p.value.eq_ignore_ascii_case(&e.value))).collect::<Vec<_>>();
    all.extend(own);
    all
}

/// What Winy took out: `process|powershell.exe`, and when (ms). In HKLM, where only an administrator can write.
pub const TAKEN: &str = r"HKLM\SOFTWARE\Winy\exclusions";

pub fn taken() -> Vec<(List, String, u64)> {
    let one = |name: String| {
        let (code, value) = name.split_once('|')?;
        Some((List::from_code(code)?, value.to_string(), reg::get_text(TAKEN, &name)?.parse().ok()?))
    };
    reg::values(TAKEN).into_iter().filter_map(|v| one(v.0)).collect()
}

/// The dangerous ones with the name each is remembered by, one of a kind. One that came back after Winy took it out has another
/// name, so it is told again.
fn risky(all: Vec<Entry>, taken: &[(List, String, u64)], at: &Places) -> Vec<(String, Entry)> {
    let mut out: Vec<(String, Entry)> = vec![];
    for e in all {
        let Some(mut id) = risk(e.list, &e.value, at) else { continue };
        if let Some(when) = taken.iter().filter(|t| risk(t.0, &t.1, at).as_ref() == Some(&id)).map(|t| t.2).max() {
            id += &format!("|{when}");
        }
        if !out.iter().any(|o| o.0 == id) {
            out.push((id, e));
        }
    }
    out
}

pub fn dangerous() -> Vec<(String, Entry)> {
    risky(local(), &taken(), &Places::here())
}

const TOLD: &str = "exclusions.txt";

/// Whether `untold` has something to give.
pub fn is_news(now: &[(String, Entry)]) -> bool {
    let told = known::lines(TOLD);
    now.iter().any(|e| !told.contains(&e.0))
}

/// The dangerous ones that were not told yet. The first look tells too: they may be older than Winy.
pub fn untold(now: &[(String, Entry)]) -> Vec<Entry> {
    let ids: Vec<String> = now.iter().map(|e| e.0.clone()).collect();
    known::untold(TOLD, &ids).into_iter().map(|i| now[i].1.clone()).collect()
}

pub fn head() -> &'static str {
    t!("Defender это не проверяет", "Defender does not check this", ja: "Defender は次のものを検査しません", pt: "O Defender não verifica isto", zh: "Defender 不检查以下内容", es: "Defender no analiza esto", de: "Defender prüft das nicht", fr: "Defender ne vérifie pas ceci", tr: "Defender şunları denetlemiyor", tw: "Defender 不會檢查以下項目", ko: "Defender가 검사하지 않는 항목", uk: "Defender цього не перевіряє", id: "Defender tidak memeriksa ini")
}

pub fn was_it_you() -> &'static str {
    t!("Это настроила программа или человек. Это были вы?", "A program or a person set this. Was it you?", ja: "プログラムか誰かがこの設定をしました。あなたですか?", pt: "Um programa ou uma pessoa configurou isso. Foi você?", zh: "这是某个程序或某人设置的。是您吗？", es: "Lo configuró un programa o una persona. ¿Fuiste tú?", de: "Ein Programm oder eine Person hat das eingestellt. Waren Sie das?", fr: "Un programme ou une personne l’a réglé. Était-ce vous ?", tr: "Bunu bir program veya bir kişi ayarladı. Siz miydiniz?", tw: "這是某個程式或某人設定的。是您嗎？", ko: "프로그램이나 누군가가 설정했습니다. 본인이 하셨나요?", uk: "Це налаштувала програма або людина. Це були ви?", id: "Ini diatur oleh program atau seseorang. Apakah itu Anda?")
}

/// In words: "Everything on drive C:", "Files that powershell.exe opens".
pub fn text(list: List, value: &str) -> String {
    let v = value.trim().trim_matches('"');
    match list {
        List::Path => {
            let p = v.trim_end_matches(['*', '\\', '/']);
            if p.len() == 2 && p.ends_with(':') {
                return tf!("Всё на диске {p}", "Everything on drive {p}", ja: "ドライブ {p} のすべて", pt: "Tudo na unidade {p}", zh: "驱动器 {p} 上的所有内容", es: "Todo en la unidad {p}", de: "Alles auf Laufwerk {p}", fr: "Tout le lecteur {p}", tr: "{p} sürücüsündeki her şey", tw: "磁碟機 {p} 上的所有內容", ko: "드라이브 {p}의 모든 항목", uk: "Усе на диску {p}", id: "Semua isi drive {p}");
            }
            let p = if p.is_empty() { v } else { p };
            tf!("Всё в папке {p}", "Everything in {p}", ja: "{p} 内のすべて", pt: "Tudo em {p}", zh: "{p} 中的所有内容", es: "Todo en {p}", de: "Alles in {p}", fr: "Tout dans {p}", tr: "{p} içindeki her şey", tw: "{p} 中的所有內容", ko: "{p}의 모든 항목", uk: "Усе в папці {p}", id: "Semua isi {p}")
        }
        List::Process => tf!("Файлы, которые открывает {v}", "Files that {v} opens", ja: "{v} が開くファイル", pt: "Arquivos que {v} abre", zh: "{v} 打开的文件", es: "Archivos que abre {v}", de: "Dateien, die {v} öffnet", fr: "Fichiers ouverts par {v}", tr: "{v} tarafından açılan dosyalar", tw: "{v} 開啟的檔案", ko: "{v}이(가) 여는 파일", uk: "Файли, які відкриває {v}", id: "Berkas yang dibuka {v}"),
        List::Extension => {
            let v = format!(".{}", v.trim_start_matches(['*', '.']));
            tf!("Все файлы {v}", "All {v} files", ja: "すべての {v} ファイル", pt: "Todos os arquivos {v}", zh: "所有 {v} 文件", es: "Todos los archivos {v}", de: "Alle {v}-Dateien", fr: "Tous les fichiers {v}", tr: "Tüm {v} dosyaları", tw: "所有 {v} 檔案", ko: "모든 {v} 파일", uk: "Усі файли {v}", id: "Semua berkas {v}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at() -> Places {
        Places { windows: r"c:\windows".into(), programs: [r"c:\program files".into(), r"c:\program files (x86)".into()], data: r"c:\programdata".into(), users: r"c:\users".into() }
    }

    #[test]
    fn folders_that_hide_too_much_are_found() {
        let at = at();
        for v in ["C:", r"C:\", "C:/", r"C:\*", r"C:\*.*", "%SystemDrive%", r"%systemdrive%\", r"C:\:{ScanTrigger:OnAccess}"] {
            assert_eq!(risk(List::Path, v, &at).as_deref(), Some("path|c:"), "{v}");
        }
        for v in [r"D:\", r"C:\Users", r"C:\Users\*", r"C:\Users\joe", r"C:\Users\joe\AppData", r"C:\Users\joe\AppData\Roaming\", r"C:\Users\joe\AppData\Local\Temp", "%windir%", r"C:\Windows\System32", r"C:\ProgramData", r"C:\Program Files", r"C:\Program Files (x86)", "%TEMP%", "*"] {
            assert!(risk(List::Path, v, &at).is_some(), "{v}");
        }
        for v in [
            r"C:\*\*\AppData\Roaming", r"C:\Users\joe\AppData\*\*.exe", r"C:\Users\joe\AppData\*\Temp", r"C:\Users\joe\*\Roaming", r"C:\Users\*\AppData\Roaming\*.exe", r"C:\Users\joe\AppData\Roaming\*.exe", r"C:\Windows\System32\*.dll", r"C:\Us*", r"C:\*\System32", r"?:\", "%PUBLIC%", r"%TMP%\",
        ] {
            assert!(risk(List::Path, v, &at).is_some(), "{v}");
        }
        for v in [r"C:\*\Build", r"C:\*\node_modules", r"C:\*.exe", r"C:\Dev\*.exe", r"C:\Users\joe\Documents\*.exe", r"C:\Users\*\.cargo", r"C:\Users\joe\*\bin", r"D:\*\bin", r"C:\Users\joe\AppData\Roaming\*.log"] {
            assert_eq!(risk(List::Path, v, &at), None, "{v}");
        }
        for v in [r"C:\Dev", r"E:\Games", r"C:\Users\joe\Documents", r"C:\Users\joe\.cargo", r"C:\Users\joe\AppData\Local\npm-cache", r"C:\Program Files\Winy", r"C:\Program Files\Epic Games", r"C:\ProgramData\x", r"D:\Steam\steamapps\common", "%userprofile%", r"C:\Win", ""] {
            assert_eq!(risk(List::Path, v, &at), None, "{v}");
        }
    }

    #[test]
    fn a_star_takes_any_letters() {
        for (p, t) in [("*", ""), ("*", "abc"), ("a*c", "abbc"), ("*b*", "abc"), ("?b?", "abc"), ("a*b*c", "aXbXbc"), ("", "")] {
            assert!(fits(p, t), "{p} {t}");
        }
        for (p, t) in [("", "a"), ("?", ""), ("a*c", "abcd"), ("*b", "abc"), ("??", "a"), (&"*a".repeat(40), &"a".repeat(39))] {
            assert!(!fits(p, t), "{p} {t}");
        }
    }

    #[test]
    fn programs_and_types_that_malware_uses_are_found() {
        let at = at();
        for v in ["powershell.exe", "AddInProcess.exe", r"C:\Windows\System32\cmd.exe", "MSBuild.EXE", r"C:\Users\*", "*", "*.exe", "power*.exe", r"C:\Windows\System32\*.exe", r"C:\Windows\System32\WindowsPowerShell\v1.0\power*.exe"] {
            assert!(risk(List::Process, v, &at).is_some(), "{v}");
        }
        assert_eq!(risk(List::Process, r"C:\Windows\System32\cmd.exe", &at), risk(List::Process, "CMD.exe", &at), "told once");
        for v in ["cargo.exe", "rustc.exe", "devenv.exe", "game.exe", r"C:\Program Files\App\app.exe", r"C:\Dev\bin\*.exe", r"C:\Dev\bin\c*.exe", "rust*.exe"] {
            assert_eq!(risk(List::Process, v, &at), None, "{v}");
        }
        assert!(["exe", ".EXE", "*.ps1"].iter().all(|v| risk(List::Extension, v, &at).is_some()));
        assert!([".log", "obj", "vhdx", ""].iter().all(|v| risk(List::Extension, v, &at).is_none()));
    }

    #[test]
    fn one_that_came_back_is_told_again() {
        let e = |list, value: &str| Entry { list, value: value.into(), policy: false };
        let all = vec![e(List::Path, r"C:\"), e(List::Path, r"C:\*"), e(List::Path, r"C:\Dev"), e(List::Process, "powershell.exe")];
        let ids = |taken: &[(List, String, u64)]| risky(all.clone(), taken, &at()).into_iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(ids(&[]), ["path|c:", "process|powershell.exe"]);
        assert_eq!(ids(&[(List::Process, "PowerShell.exe".into(), 5)]), ["path|c:", "process|powershell.exe|5"]);
    }

    #[test]
    fn it_is_said_in_words() {
        assert_eq!(text(List::Path, r"C:\"), "Всё на диске C:");
        assert_eq!(text(List::Path, r"C:\Users\*"), r"Всё в папке C:\Users");
        assert!(text(List::Process, "powershell.exe").ends_with("powershell.exe") && text(List::Extension, "*.exe").ends_with(" .exe"));
        assert!(List::ALL.into_iter().all(|l| List::from_code(l.code()) == Some(l) && l.property().starts_with("Exclusion")));
    }
}
