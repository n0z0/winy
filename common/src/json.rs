//! Writing JSON by hand: reports are small and their fields fixed.
use std::fmt::Write;

/// A JSON string, with its quotes.
pub fn text(v: &str) -> String {
    let mut out = String::from("\"");
    for c in v.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0}'..='\u{1f}' => write!(out, "\\u{:04x}", u32::from(c)).unwrap(),
            _ => out.push(c),
        }
    }
    out + "\""
}

/// The text of a message that is one JSON string. None: something else, or broken.
pub fn read_text(json: &str) -> Option<String> {
    let mut left = json.trim().strip_prefix('"')?.strip_suffix('"')?.chars();
    let mut out: Vec<u16> = vec![];
    let mut unit = [0; 2];
    while let Some(c) = left.next() {
        let c = match c {
            '"' => return None,
            '\\' => match left.next()? {
                'u' => {
                    let hex: String = left.by_ref().take(4).collect();
                    out.push(u16::from_str_radix(&hex, 16).ok().filter(|_| hex.len() == 4)?);
                    continue;
                }
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                'b' => '\u{8}',
                'f' => '\u{c}',
                c @ ('"' | '\\' | '/') => c,
                _ => return None,
            },
            c => c,
        };
        out.extend_from_slice(c.encode_utf16(&mut unit));
    }
    Some(String::from_utf16_lossy(&out))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_string_is_read_as_it_was_written() {
        for v in ["", "a\tb\nc", r#"C:\x "y""#, "Dokumen é 文 😀"] {
            assert_eq!(super::read_text(&super::text(v)).as_deref(), Some(v));
        }
        assert_eq!(super::read_text(r#" "\ud83d\ude00\/" "#).as_deref(), Some("😀/"));
        for bad in ["", "\"", "{}", r#""a"b""#, r#""\u12""#, r#""\x""#, r#""\"#] {
            assert_eq!(super::read_text(bad), None, "{bad}");
        }
    }

    #[test]
    fn quotes_backslashes_and_control_characters_are_escaped() {
        assert_eq!(super::text("a \"b\" C:\\x\n"), r#""a \"b\" C:\\x\u000a""#);
    }
}
