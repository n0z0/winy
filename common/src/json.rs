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

#[cfg(test)]
mod tests {
    #[test]
    fn quotes_backslashes_and_control_characters_are_escaped() {
        assert_eq!(super::text("a \"b\" C:\\x\n"), r#""a \"b\" C:\\x\u000a""#);
    }
}
