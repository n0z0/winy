//! The command of something that starts by itself, as rows. What was written so that nobody can read it is shown as text; nothing
//! of it is ever run.
use super::{autoruns::tail, notices::command_label, *};
use winy_common::bait::{self, Encoded};

/// As many letters fit into a row of the smallest window.
const WIDE: usize = 48;
const LONG: usize = 66;

pub(super) fn plain_label() -> &'static str {
    t!("Обычным текстом", "In plain text", ja: "平文", pt: "Em texto simples", zh: "明文", es: "En texto normal", de: "Im Klartext", fr: "En texte clair", tr: "Düz metin olarak", tw: "純文字", ko: "일반 텍스트", uk: "Звичайним текстом", id: "Dalam teks biasa")
}

/// From the name of the program on: its folders are in the row above.
pub(super) fn beginning(line: &str, file: &str) -> String {
    let bare = line.trim_start().trim_start_matches('"');
    let name = file.rsplit('\\').next().unwrap_or(file);
    let whole = match bare.get(..file.len()) {
        Some(f) if !file.is_empty() && f.eq_ignore_ascii_case(file) => format!("{name}{}", bare[file.len()..].strip_prefix('"').unwrap_or(&bare[file.len()..])),
        _ => line.to_string(),
    };
    bait::visible(&whole, 160)
}

/// `text` in at most `most` rows, broken between words where there are any.
fn wrapped(text: &str, most: usize) -> Vec<String> {
    let (mut out, mut rest): (Vec<String>, Vec<char>) = (vec![], text.chars().collect());
    while !rest.is_empty() && out.len() < most {
        let end = if rest.len() <= WIDE { rest.len() } else { rest[..WIDE].iter().rposition(|c| *c == ' ').filter(|i| *i > WIDE / 2).unwrap_or(WIDE) };
        let row: String = rest.drain(..end).collect();
        out.push(row.trim().into());
    }
    if let Some(last) = out.last_mut().filter(|_| !rest.is_empty()) {
        last.push('…');
    }
    out
}

/// What it means and what it says.
pub(super) fn disguised(code: &Encoded, most: usize) -> Vec<Row> {
    let says = wrapped(&bait::visible(&code.text, 4000), most);
    let about = bait::disguised().into_iter().map(String::from).chain([format!("{}:", plain_label())]);
    about.chain(says).map(|s| Row::Info(s, String::new())).collect()
}

/// For the details of a notice: a short command whole, of a long one both ends.
pub(super) fn rows(command: &str, file: &str) -> Vec<Row> {
    if let Some(code) = bait::encoded(command) {
        let mut out = vec![Row::Info(command_label().into(), beginning(&code.line, file))];
        out.extend(disguised(&code, 4));
        return out;
    }
    let end = Row::Info(command_label().into(), tail(command, LONG));
    if command.chars().count() <= LONG { vec![end] } else { vec![Row::Info(command_label().into(), beginning(command, file)), Row::Info(String::new(), tail(command, LONG))] }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PS: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
    /// Write-Output 'winy test'
    const CODE: &str = "VwByAGkAdABlAC0ATwB1AHQAcAB1AHQAIAAnAHcAaQBuAHkAIAB0AGUAcwB0ACcA";

    fn info(rows: &[Row]) -> Vec<(&str, &str)> {
        rows.iter().filter_map(|r| if let Row::Info(a, b) = r { Some((a.as_str(), b.as_str())) } else { None }).collect()
    }

    #[test]
    fn the_switches_and_the_hidden_text_are_shown() {
        let r = rows(&format!("\"{PS}\" -WindowStyle Hidden -NoProfile -enc {CODE}"), PS);
        let r = info(&r);
        assert_eq!(r[0].1, "powershell.exe -WindowStyle Hidden -NoProfile -enc …");
        assert!(r.iter().any(|x| x.0 == "Write-Output 'winy test'"), "{r:?}");
        assert!(!r.iter().any(|x| x.0.contains("VwBy") || x.1.contains("VwBy")), "{r:?}");
    }

    #[test]
    fn a_short_command_is_one_row_and_a_long_one_shows_both_ends() {
        assert_eq!(info(&rows(r"C:\x\nvchost.exe -k", r"C:\x\nvchost.exe")), [(command_label(), r"C:\x\nvchost.exe -k")]);
        let long = format!(r"C:\x\up.exe --first {} --last", "y".repeat(90));
        let r = rows(&long, r"c:\X\up.exe");
        let r = info(&r);
        assert!(r.len() == 2 && r[0].1.starts_with("up.exe --first") && r[1].1.ends_with("--last"), "{r:?}");
    }

    #[test]
    fn a_long_text_ends_after_its_rows() {
        let r = wrapped(&"word ".repeat(100), 3);
        assert!(r.len() == 3 && r[2].ends_with('…') && r.iter().all(|l| l.chars().count() <= WIDE + 1 && !l.starts_with(' ')), "{r:?}");
        assert_eq!(wrapped(&"x".repeat(50), 4), ["x".repeat(48), "xx".into()]);
        assert!(wrapped("", 4).is_empty());
    }
}
