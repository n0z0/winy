//! What a line of install.log looks like: people read it, and send it when something failed. No Windows call (also a test target).

/// The sentence of a PowerShell error, without the place in the script and the "+ ..." lines under it. Those are the same in every
/// language: the line before the first "+" names the place.
pub(crate) fn sentence(error: &str) -> String {
    let lines: Vec<&str> = error.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let end = lines.iter().position(|l| l.starts_with('+')).map_or(lines.len(), |plus| plus.saturating_sub(1).max(1));
    lines[..end].join(" ")
}

/// `[2026-12-28 17:20:24] topbar: installed`, on one line whatever the text.
pub(crate) fn line(when: [u16; 6], text: &str) -> String {
    let [y, mo, d, h, mi, s] = when;
    let text = text.split(['\r', '\n']).map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" / ");
    format!("[{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}] {text}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_powershell_error_is_one_sentence() {
        let long = "Checkpoint-Computer : This functionality is not supported on this operating system.\r\nAt line:1 char:1\r\n+ Checkpoint-Computer -Description 'x'\r\n+ ~~~~~\r\n    + CategoryInfo          : InvalidOperation: (:) [Checkpoint-Computer]\r\n";
        assert_eq!(sentence(long), "Checkpoint-Computer : This functionality is not supported on this operating system.");
        assert_eq!(sentence("Vorgang\r\nabgelehnt\r\nIn Zeile:1 Zeichen:1\r\n+ x\r\n"), "Vorgang abgelehnt");
        assert_eq!(sentence("only this"), "only this");
        assert_eq!(sentence("+ odd"), "+ odd");
        assert_eq!(sentence(""), "");
    }

    #[test]
    fn a_line_of_the_log_stays_one_line() {
        assert_eq!(line([2026, 12, 8, 7, 5, 9], "topbar: installed "), "[2026-12-08 07:05:09] topbar: installed");
        assert_eq!(line([2026, 12, 8, 7, 5, 9], "a: x\r\n\r\n y\n"), "[2026-12-08 07:05:09] a: x / y");
    }
}
