//! What Winy's extension for Edge and Chrome asks (`extension/`), as these browsers ask no program by themselves. A page's extension knows a
//! file's name, size and content but not where it lies, so it is compared with the office files. First only the sizes are asked
//! about: for nearly every file that is all, and nothing of it is read.
//!
//! The question is one text. First line: "sizes" or "look", a tab, the page. Then a line for each file: its size, a tab, and for "look" what
//! stands at `copy::places`, in hex.
use super::{copy::{self, Found}, rule, say};
use crate::json;

fn unhex(s: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = s.chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect::<Option<_>>()?;
    let pairs = digits.chunks_exact(2);
    pairs.remainder().is_empty().then(|| pairs.map(|d| d[0] << 4 | d[1]).collect())
}

fn list(v: &[usize]) -> String {
    v.iter().map(usize::to_string).collect::<Vec<_>>().join(",")
}

/// The answer as JSON; None for a question that makes no sense. "sizes": the files to look at. "look": those that may not go, and those
/// that could not be compared, with what to tell the person.
pub fn answer(question: &str, folders: &[String], sites: &[String]) -> Option<String> {
    let mut lines = question.split('\n');
    let (what, url) = lines.next()?.split_once('\t')?;
    let files: Vec<(u64, &str)> = lines.map(|l| l.split_once('\t').and_then(|(size, c)| Some((size.parse().ok()?, c)))).collect::<Option<_>>()?;
    let free = folders.is_empty() || rule::host(url).is_none() || rule::allowed(url, sites);
    let which = |f: &dyn Fn(&(u64, &str)) -> bool| -> Vec<usize> { files.iter().enumerate().filter(|(_, x)| !free && f(x)).map(|(i, _)| i).collect() };
    match what {
        "sizes" => Some(format!("{{\"look\":[{}]}}", list(&which(&|(size, _)| copy::like(*size, None, folders) != Found::No)))),
        "look" => {
            let found: Vec<Found> = files.iter().map(|(size, c)| if free { Found::No } else { unhex(c).map_or(Found::Unsure, |c| copy::like(*size, Some(&c), folders)) }).collect();
            let these = |want: Found| list(&found.iter().enumerate().filter(|(_, f)| **f == want).map(|(i, _)| i).collect::<Vec<_>>());
            Some(format!(
                "{{\"refuse\":[{}],\"unsure\":[{}],\"refused\":{},\"warning\":{},\"upload\":{},\"cancel\":{}}}",
                these(Found::Copy), these(Found::Unsure), json::text(&say::refused(url)), json::text(&say::unsure(url)), json::text(say::upload()), json::text(say::cancel()),
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_the_size_then_the_content() {
        let top = std::env::temp_dir().join(format!("winy-office-ask-{}", std::process::id()));
        std::fs::create_dir_all(&top).unwrap();
        std::fs::write(top.join("a.pdf"), b"office").unwrap();
        let (folders, sites) = ([top.to_string_lossy().into_owned()], ["kantor.co.id".to_string()]);
        let ask = |q: &str| answer(q, &folders, &sites);
        let page = "https://www.scribd.com/upload";
        assert_eq!(ask(&format!("sizes\t{page}\n5\t\n6\t\n0\t")).as_deref(), Some("{\"look\":[1]}"));
        assert_eq!(ask("sizes\thttps://drive.kantor.co.id/\n6\t").as_deref(), Some("{\"look\":[]}"));
        let same = ask(&format!("look\t{page}\n6\t6f6666696365\n6\t6f6666696366\n6\tzz")).unwrap();
        assert!(same.starts_with("{\"refuse\":[0],\"unsure\":[2],") && same.contains("Scribd"), "{same}");
        assert_eq!(answer(&format!("sizes\t{page}\n6\t"), &[], &sites).as_deref(), Some("{\"look\":[]}"));
        for bad in ["", "sizes", "other\thttps://a.b/\n1\t", "sizes\thttps://a.b/\nx\t", "sizes\thttps://a.b/\n1"] {
            assert_eq!(ask(bad), None, "{bad}");
        }
        std::fs::remove_dir_all(&top).unwrap();
    }
}
