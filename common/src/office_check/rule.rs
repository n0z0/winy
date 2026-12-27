//! Which file may not go to which page. Pure.

/// "https://user@Docs.Kantor.co.id:443/x" -> "docs.kantor.co.id". None: no page on the internet.
pub fn host(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    if !["http", "https"].contains(&scheme.to_ascii_lowercase().as_str()) {
        return None;
    }
    let place = rest.split(['/', '?', '#', '\\']).next()?;
    let place = place.rsplit('@').next()?;
    let name = if place.starts_with('[') { place.split_inclusive(']').next()? } else { place.split(':').next()? };
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    (!name.is_empty()).then_some(name)
}

/// Whether the page belongs to one of the sites of the office: the site itself, or a part of it.
pub fn allowed(url: &str, sites: &[String]) -> bool {
    let Some(h) = host(url) else { return false };
    sites.iter().any(|s| h == *s || h.strip_suffix(s.as_str()).is_some_and(|front| front.ends_with('.')))
}

/// A path as Windows compares it, without the prefix for long ones.
pub fn plain(path: &str) -> String {
    let p = path.replace('/', "\\");
    let p = p.strip_prefix(r"\\?\").filter(|r| r.as_bytes().get(1) == Some(&b':')).unwrap_or(&p);
    p.trim_end_matches('\\').to_lowercase()
}

/// Whether the file, or the dropped folder, lies in an office folder; a folder that holds one counts too.
pub fn from_office(path: &str, folders: &[String]) -> bool {
    let p = plain(path);
    let within = |a: &str, b: &str| a == b || a.strip_prefix(b).is_some_and(|r| r.starts_with('\\'));
    folders.iter().map(|f| plain(f)).any(|f| within(&p, &f) || within(&f, &p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_of_the_office_is_known_by_its_whole_name() {
        let sites = ["kantor.co.id".to_string()];
        for (url, is) in [
            ("https://kantor.co.id/x", true), ("https://Docs.Kantor.co.id:8443/a?b", true), ("https://kantor.co.id.", true), ("http://me@kantor.co.id/", true),
            ("https://bukankantor.co.id/", false), ("https://kantor.co.id.evil.com/", false), ("https://evil.com/kantor.co.id", false), ("https://kantor.co.id@evil.com/", false),
            (r"https://evil.com\@kantor.co.id/", false), ("file:///D:/kantor.co.id", false), ("kantor.co.id", false), ("", false),
        ] {
            assert_eq!(allowed(url, &sites), is, "{url}");
        }
        assert_eq!(host("http://[::1]:80/x").as_deref(), Some("[::1]"));
    }

    #[test]
    fn a_file_is_of_the_office_by_where_it_lies() {
        let folders = [r"D:\Kantor".to_string()];
        for (p, is) in [
            (r"D:\Kantor\a.pdf", true), (r"d:\KANTOR\2026\b.pdf", true), (r"\\?\D:\Kantor\a.pdf", true), ("D:/Kantor/a.pdf", true), (r"D:\Kantor", true), (r"D:\", true),
            (r"D:\Kantor2\a.pdf", false), (r"C:\Kantor\a.pdf", false), (r"D:\Foto\Kantor.pdf", false),
        ] {
            assert_eq!(from_office(p, &folders), is, "{p}");
        }
    }
}
