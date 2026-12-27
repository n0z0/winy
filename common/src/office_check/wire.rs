//! What a browser asks a local program before a page gets a file, and the answer: the few fields that are needed of Chromium's
//! `content_analysis_sdk` (`analysis.proto`). Firefox and Edge speak it over a named pipe, one message each way. Pure.

#[derive(Default, Debug, PartialEq)]
pub struct Request {
    pub token: Vec<u8>,
    pub tags: Vec<Vec<u8>>,
    /// The file on this PC; None when text is asked about, which is never looked at.
    pub path: Option<String>,
    /// The page that wants it.
    pub url: String,
}

/// One field: its number, and its bytes (empty for a number). None: broken.
type Field<'a> = (u64, &'a [u8]);

fn varint(b: &mut &[u8]) -> Option<u64> {
    let mut out = 0u64;
    for shift in (0..64).step_by(7) {
        let (&c, rest) = b.split_first()?;
        *b = rest;
        out |= u64::from(c & 127) << shift;
        if c < 128 {
            return Some(out);
        }
    }
    None
}

fn fields(mut b: &[u8]) -> Option<Vec<Field<'_>>> {
    let mut out = vec![];
    while !b.is_empty() {
        let key = varint(&mut b)?;
        let len = match key & 7 {
            0 => {
                varint(&mut b)?;
                0
            }
            1 => 8,
            2 => usize::try_from(varint(&mut b)?).ok()?,
            5 => 4,
            _ => return None,
        };
        let (data, rest) = b.split_at_checked(len)?;
        b = rest;
        out.push((key >> 3, if key & 7 == 2 { data } else { &[] }));
    }
    Some(out)
}

/// None: no question (the browser says what it did with an answer, or takes a question back), or nothing we understand.
pub fn read(message: &[u8]) -> Option<Request> {
    let request = fields(message)?.into_iter().find(|f| f.0 == 1)?.1;
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let mut r = Request::default();
    for (n, data) in fields(request)? {
        match n {
            5 => r.token = data.to_vec(),
            11 => r.tags.push(data.to_vec()),
            14 => r.path = Some(text(data)),
            10 => r.url = fields(data)?.into_iter().find(|f| f.0 == 1).map(|f| text(f.1)).unwrap_or_default(),
            _ => {}
        }
    }
    Some(r)
}

fn put(out: &mut Vec<u8>, number: u8, data: &[u8]) {
    out.push(number << 3 | 2);
    let mut n = data.len();
    while n > 127 {
        out.push(n as u8 & 127 | 128);
        n >>= 7;
    }
    out.push(n as u8);
    out.extend_from_slice(data);
}

pub fn answer(r: &Request, v: super::Verdict) -> Vec<u8> {
    use super::Verdict::*;
    const SUCCESS: [u8; 2] = [2 << 3, 1];
    // the action of the rule that was broken: 2 warns, 3 blocks
    let action = match v { Allow => None, Unsure => Some(2), Refuse => Some(3) };
    let mut response = vec![];
    put(&mut response, 1, &r.token);
    // a result for every tag, and one without a tag for a browser that names none
    let tags: Vec<Option<&Vec<u8>>> = if r.tags.is_empty() { vec![None] } else { r.tags.iter().map(Some).collect() };
    for tag in tags {
        let mut result = vec![];
        if let Some(t) = tag {
            put(&mut result, 1, t);
        }
        result.extend(SUCCESS);
        if let Some(a) = action {
            let mut rule = vec![1 << 3, a];
            put(&mut rule, 2, b"Winy");
            put(&mut rule, 3, b"winy-office");
            put(&mut result, 3, &rule);
        }
        put(&mut response, 4, &result);
    }
    let mut out = vec![];
    put(&mut out, 1, &response);
    out
}

#[cfg(test)]
mod tests {
    use super::{super::Verdict, *};

    fn asked(path: &str, tags: &[&str]) -> Vec<u8> {
        let (mut meta, mut req, mut out) = (vec![], vec![], vec![]);
        put(&mut meta, 1, b"https://www.scribd.com/upload");
        put(&mut meta, 2, b"x");
        put(&mut req, 5, b"token-1");
        req.extend([9 << 3, 1]); // which connector, a number
        put(&mut req, 10, &meta);
        tags.iter().for_each(|t| put(&mut req, 11, t.as_bytes()));
        put(&mut req, 14, path.as_bytes());
        req.extend([15 << 3, 0xff, 0xff, 0x03]); // until when
        put(&mut out, 1, &req);
        out
    }

    #[test]
    fn a_question_is_read() {
        let long = format!(r"D:\Kantor\{}.pdf", "é".repeat(200));
        let r = read(&asked(&long, &["dlp"])).unwrap();
        assert_eq!((r.token.as_slice(), r.path.as_deref(), r.url.as_str()), (b"token-1".as_slice(), Some(long.as_str()), "https://www.scribd.com/upload"));
        assert_eq!(r.tags, [b"dlp".to_vec()]);
    }

    #[test]
    fn broken_messages_and_other_ones_are_no_question() {
        let whole = asked(r"D:\a.pdf", &["dlp"]);
        for cut in 1..whole.len() {
            assert_eq!(read(&whole[..cut]), None, "{cut}");
        }
        for other in [&b""[..], &[0xff; 30], &[2 << 3 | 2, 0], &[1 << 3 | 2, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 1]] {
            assert_eq!(read(other), None);
        }
    }

    #[test]
    fn an_answer_has_the_token_the_tag_and_the_verdict() {
        let r = Request { token: b"t".to_vec(), tags: vec![b"dlp".to_vec()], ..Default::default() };
        assert_eq!(answer(&r, Verdict::Allow), [10, 12, 10, 1, b't', 34, 7, 10, 3, b'd', b'l', b'p', 16, 1]);
        let no = answer(&r, Verdict::Refuse);
        assert!(no.windows(5).any(|w| w == [8, 3, 18, 4, b'W']), "{no:?}");
        assert_eq!(answer(&Request::default(), Verdict::Allow), [10, 6, 10, 0, 34, 2, 16, 1]);
    }
}
