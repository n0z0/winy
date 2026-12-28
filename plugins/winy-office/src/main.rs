//! winy-office.exe: answers Winy's extension in Edge and Chrome, "may this file go to this page?" (`common::office_check::ask`). The
//! browser starts it for one question ("native messaging": a length in four bytes, then JSON, on stdin and stdout) and it ends after the answer.
//! In the account for lending it is also the button that leads back to the owner (`back.rs`).
#![windows_subsystem = "windows"]
mod back;
use std::io::{Read, Write};
use winy_common::{json, lend, office_check::ask};

/// A question about very many files at once is longer than anybody drops on a page.
const MOST: u32 = 64 << 20;

/// `{"ask":"..."}`: a browser passes only objects on.
fn text(message: &str) -> Option<String> {
    json::read_text(message.trim().strip_prefix("{\"ask\":")?.strip_suffix('}')?)
}

fn main() -> std::io::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("--back") => return { back::run(); Ok(()) },
        Some("--leave") => return { back::leave(); Ok(()) },
        _ => {} // a browser names its file and the extension
    }
    let (mut from, mut to) = (std::io::stdin().lock(), std::io::stdout().lock());
    let mut size = [0; 4];
    from.read_exact(&mut size)?;
    let size = u32::from_ne_bytes(size);
    if size > MOST {
        return Ok(());
    }
    let mut question = vec![0; size as usize];
    from.read_exact(&mut question)?;
    // no answer is an error for the extension: it warns
    let Some(a) = text(&String::from_utf8_lossy(&question)).and_then(|q| ask::answer(&q, &lend::folders(), &lend::sites())) else { return Ok(()) };
    to.write_all(&(a.len() as u32).to_ne_bytes())?;
    to.write_all(a.as_bytes())?;
    to.flush()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_question_is_taken_out_of_its_message() {
        assert_eq!(super::text(r#"{"ask":"sizes\thttps://a.b/\n1\t"}"#).as_deref(), Some("sizes\thttps://a.b/\n1\t"));
        for bad in ["", "{}", r#""x""#, r#"{"ask":1}"#, r#"{"ask":"a","b":"c"}"#] {
            assert_eq!(super::text(bad), None, "{bad}");
        }
    }
}
