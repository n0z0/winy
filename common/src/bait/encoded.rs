//! The code behind `powershell -EncodedCommand`: Base64, which nobody can read at a glance. It is turned back into text to be shown,
//! never to be run. Only what really becomes text counts: `robocopy ... /E` inside a PowerShell line hides nothing.
use crate::style::b64url_decode;

/// What PowerShell would run is in the line, but not to be read.
#[derive(Debug, PartialEq)]
pub struct Encoded {
    /// The line with `…` in place of every code.
    pub line: String,
    /// What the codes say, one after the other.
    pub text: String,
}

/// Windows takes no longer line.
const MOST: usize = 32_767;

/// cmd and PowerShell pass over these: they only break a word up.
fn is_filler(c: char) -> bool {
    matches!(c, '^' | '`' | '\\')
}

/// Any beginning of "-EncodedCommand", and "-ec": not -ea, -ep or -ex.
fn is_switch(word: &str) -> bool {
    let w: String = word.chars().filter(|&c| !is_filler(c) && c != '"' && c != '\'').collect::<String>().to_lowercase();
    let Some(w) = w.strip_prefix(['-', '/', '–', '—', '―']) else { return false };
    let w = w.strip_prefix('-').unwrap_or(w);
    w == "ec" || (!w.is_empty() && "encodedcommand".starts_with(w))
}

/// The value that begins at or after `from`: where it stands, and its letters. In quotes it may have spaces.
fn value(line: &str, from: usize) -> (usize, usize, String) {
    let (mut start, mut end, mut code, mut open) = (from, from, String::new(), None);
    for (i, c) in line[from..].char_indices().map(|(i, c)| (from + i, c)) {
        match c {
            _ if c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=') => {
                if code.is_empty() {
                    start = i;
                }
                code.push(c);
                end = i + 1;
            }
            _ if is_filler(c) => {}
            '"' | '\'' if open == Some(c) => open = None,
            // a quote that was open before the value ends it
            '"' | '\'' if open.is_none() && (code.is_empty() || line[..start].matches(c).count() % 2 == 0) => open = Some(c),
            _ if c.is_whitespace() && (code.is_empty() || open.is_some()) => {}
            _ => break,
        }
    }
    (start, end, code)
}

/// UTF-16, as PowerShell wants it. A line can have been cut short: then what is whole at its beginning counts.
fn text(code: &str) -> Option<String> {
    let code = code.trim_end_matches('=');
    let bytes = b64url_decode(code).or_else(|| b64url_decode(&code[..code.len() / 4 * 4]))?;
    let units: Vec<u16> = bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    (units.iter().filter(|&&c| matches!(c, 9 | 10 | 13 | 32..=126)).count() >= 3).then(|| String::from_utf16_lossy(&units))
}

/// None: nothing in this line is disguised that way.
pub fn encoded(line: &str) -> Option<Encoded> {
    look(line, 3)
}

/// `deep`: a code can have another one in it.
fn look(line: &str, deep: u8) -> Option<Encoded> {
    let line: String = line.chars().take(MOST).collect();
    let low: String = line.chars().filter(|&c| !is_filler(c) && c != '"' && c != '\'' || c == '\\').collect::<String>().to_lowercase();
    if !low.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "powershell" | "pwsh")) {
        return None;
    }
    let (mut out, mut said, mut done) = (String::new(), vec![], 0);
    for word in line.split_whitespace() {
        let at = word.as_ptr() as usize - line.as_ptr() as usize;
        if at < done || !is_switch(word) {
            continue;
        }
        let (start, end, code) = value(&line, at + word.len());
        // every one of them: the first may be there to be looked at
        if let Some(t) = text(&code) {
            out += &line[done..start];
            out.push('…');
            done = end;
            said.push(match look(&t, deep.saturating_sub(1)).filter(|_| deep > 0) {
                Some(e) => format!("{}\n{}", e.line, e.text),
                None => t,
            });
        }
    }
    out += &line[done..];
    (!said.is_empty()).then(|| Encoded { line: out, text: said.join("\n") })
}

/// As one line of at most `most` letters, without what would hide or turn a part of it: control characters, marks for writing
/// from right to left, letters without width.
pub fn visible(s: &str, most: usize) -> String {
    let hidden = |c: char| c.is_control() && !c.is_whitespace() || matches!(c as u32, 0xAD | 0x61C | 0x180E | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xFEFF | 0xE0000..=0xE007F);
    let plain = |l: &str| l.chars().filter(|&c| !hidden(c)).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    // a comment ends where its line does: without a sign the next line would look like a part of it
    let all = s.split(['\n', '\r', '\u{2028}', '\u{2029}']).map(plain).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ↵ ");
    if all.chars().count() > most { all.chars().take(most).chain(['…']).collect() } else { all }
}

/// What it means, in two lines.
pub fn disguised() -> [&'static str; 2] {
    [
        crate::t!("Её команда записана так, что её нельзя прочитать", "Its command is written so that it cannot be read", ja: "コマンドが読めない形で書かれています", pt: "O comando foi escrito de modo que não se possa ler", zh: "它的命令被写成无法阅读的形式", es: "Su comando está escrito de modo que no se pueda leer", de: "Der Befehl ist so geschrieben, dass man ihn nicht lesen kann", fr: "Sa commande est écrite de façon illisible", tr: "Komutu okunamayacak biçimde yazılmış", tw: "它的命令被寫成無法閱讀的形式", ko: "명령이 읽을 수 없는 형태로 작성되어 있습니다", uk: "Її команду записано так, що її не можна прочитати", id: "Perintahnya ditulis supaya tidak bisa dibaca"),
        crate::t!("Так часто делают вредоносные программы, но и некоторые программы для компаний", "Malware often does this, some company programs too", ja: "マルウェアがよく使う方法ですが、一部の業務用プログラムも使います", pt: "Malware faz isso com frequência, alguns programas de empresas também", zh: "恶意软件常这样做，有些企业程序也会", es: "El malware lo hace a menudo, algunos programas de empresas también", de: "Schadsoftware macht das oft, manche Firmenprogramme auch", fr: "Les logiciels malveillants le font souvent, certains programmes d’entreprise aussi", tr: "Kötü amaçlı yazılımlar bunu sık yapar, bazı şirket programları da", tw: "惡意軟體常這樣做，有些企業程式也會", ko: "악성 코드가 자주 쓰는 방법이며 일부 회사용 프로그램도 사용합니다", uk: "Так часто роблять шкідливі програми, але й деякі програми для компаній", id: "Malware sering begini, sebagian program kantor juga"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::b64url_encode;

    fn code(s: &str) -> String {
        let b: Vec<u8> = s.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let c = b64url_encode(&b).replace('-', "+").replace('_', "/");
        let pad = (4 - c.len() % 4) % 4;
        c + &"=".repeat(pad)
    }

    fn says(line: &str) -> Option<String> {
        encoded(line).map(|e| e.text)
    }

    const ADD: &str = "Add-MpPreference -ExclusionProcess 'AddInProcess.exe' -Force";

    #[test]
    fn the_code_is_read_and_the_switches_stay() {
        let line = format!(r#""C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe" -ExecutionPolicy Bypass -WindowStyle Hidden -NoProfile -enc {}"#, code(ADD));
        let e = encoded(&line).unwrap();
        assert_eq!(e.text, ADD);
        assert!(e.line.ends_with("powershell.exe\" -ExecutionPolicy Bypass -WindowStyle Hidden -NoProfile -enc …"), "{}", e.line);
    }

    #[test]
    fn every_spelling_is_found() {
        let c = code(ADD);
        for switch in ["-e", "/e", "-ec", "-EnCoDedCommand", "--enc", "―enc", "–en", "-e^n^c", "\"-enc\""] {
            assert_eq!(says(&format!("pwsh.exe {switch} {c}")).as_deref(), Some(ADD), "{switch}");
        }
        let (a, b) = c.split_at(20);
        for line in [
            format!("p^ower^shell -enc {c}"),
            format!("powershell -enc \"{a} {b}\""),
            format!("powershell -enc '{a}  {b}' -x"),
            format!("powershell -enc {a}\"{b}\""),
            format!("powershell -enc {a}^{b}"),
            format!("cmd /c start /min powershell -e {c} & exit"),
            format!("cmd /c \"powershell -e {c}\" exit"),
            format!("conhost.exe --headless powershell -enc {c}"),
        ] {
            assert_eq!(says(&line).as_deref(), Some(ADD), "{line}");
        }
        assert!(encoded(&format!("powershell -enc {}", &c[..c.len() - 9])).unwrap().text.starts_with("Add-MpPreference"), "a line that was cut");
    }

    #[test]
    fn a_harmless_code_does_not_cover_another() {
        let line = format!("cmd /c rem powershell -enc {} & powershell -enc {}", code("Write-Output 'hello'"), code(ADD));
        let e = encoded(&line).unwrap();
        assert_eq!(e.text, format!("Write-Output 'hello'\n{ADD}"));
        assert_eq!(e.line, "cmd /c rem powershell -enc … & powershell -enc …");
        let inner = format!("powershell -enc {}", code(ADD));
        assert_eq!(says(&format!("powershell -e {}", code(&inner))), Some(format!("powershell -enc …\n{ADD}")));
    }

    #[test]
    fn ordinary_lines_are_left_alone() {
        for line in [
            r#"powershell.exe -Command "robocopy C:\Data D:\Backup /E /MIR""#,
            r#"powershell.exe -Command "xcopy C:\a D:\b /e""#,
            r"powershell.exe -File C:\x\deploy.ps1 -e production",
            r"powershell.exe -File C:\x\deploy.ps1 -e staging1",
            r"powershell.exe -ExecutionPolicy Bypass -File \\dc01\netlogon\logon.ps1",
            "powershell.exe -ep Bypass -ea Stop",
            "powershell.exe -enc",
            "powershell.exe -enc \"",
            "powershell.exe -enc AAECAwQFBgcICQoLDA0ODw==", // bytes, no text
            r"C:\Tools\backup.exe -e SQBFAFgAIAAxADIA",
            "",
        ] {
            assert_eq!(encoded(line), None, "{line}");
        }
    }

    #[test]
    fn no_line_is_too_odd() {
        let line = format!("pow^ershell 😀 -enc \"{} ж\" \u{202E} /e 'é", code("Ж😀 start"));
        let chars: Vec<char> = line.chars().collect();
        for n in 0..chars.len() {
            encoded(&chars[..n].iter().collect::<String>());
            encoded(&chars[n..].iter().collect::<String>());
        }
        encoded(&format!("powershell -enc {}", code("x\u{0}y").repeat(3)));
        let t = std::time::Instant::now();
        encoded(&format!("powershell{}", " /e \"a".repeat(16_000)));
        assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
    }

    #[test]
    fn what_would_hide_a_part_is_taken_out() {
        assert_eq!(visible("a\u{202E}b\u{0}c\u{200B}d\u{E0041}", 99), "abcd");
        assert_eq!(visible(&format!("# nothing{}\r\n\r\n  evil\t1", " ".repeat(300)), 99), "# nothing ↵ evil 1");
        assert_eq!(visible("abcdef", 3), "abc…");
        assert_eq!(visible("abc", 3), "abc");
    }
}
