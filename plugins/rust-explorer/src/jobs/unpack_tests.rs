use super::*;
use super::walk::JobProduct;
use crate::{undo::UndoAction, zipx};

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rx-unpack-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// A ZIP with these files, each with its own name as text; a name that ends in "/" is a folder.
fn pack(zip: &Path, names: &[&str]) {
    let mut w = zipx::Writer::new(fs::File::create(zip).unwrap());
    let one = zip.with_extension("one");
    for n in names {
        if let Some(dir) = n.strip_suffix('/') { w.add_dir(dir, (0, 0x5A21)).unwrap(); continue; }
        fs::write(&one, n).unwrap();
        w.add_prepared(zipx::prepare(n.to_string(), &one).unwrap()).unwrap();
    }
    w.finish().unwrap();
    let _ = fs::remove_file(one);
}

fn run(files: &[PathBuf], dir: &Path, to: To) -> (Vec<String>, Option<String>) {
    let all: Vec<Unpack> = files.iter().map(|f| Unpack { file: f.clone(), names: vec![], dir: dir.to_path_buf() }).collect();
    let short = |v: Vec<PathBuf>| v.iter().map(|p| p.strip_prefix(dir).unwrap().to_string_lossy().into_owned()).collect();
    match extract_now(&all, to, &Progress::new(String::new())) {
        Ok(JobProduct::Undo(UndoAction::Unpacked(v))) => (short(v), None),
        Ok(JobProduct::Partial(UndoAction::Unpacked(v), e)) => (short(v), Some(e)),
        Ok(JobProduct::None) => (vec![], None),
        Ok(_) => panic!("another product"),
        Err(e) => (vec![], Some(e.message)),
    }
}

fn text(p: PathBuf) -> String { fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display())) }

#[test]
fn here_leaves_what_is_there_alone() {
    let d = tmp("here");
    let at = d.join("at");
    fs::create_dir_all(at.join("Foto")).unwrap();
    fs::write(at.join("Foto/old.txt"), "old").unwrap();
    fs::write(at.join("A.txt"), "mine").unwrap();
    let z = d.join("all.zip");
    pack(&z, &["Foto/new.txt", "foto/two.txt", "a.txt", "a.txt", "b.txt", "deep/er/c.txt", "empty/"]);
    let (made, error) = run(std::slice::from_ref(&z), &at, To::Here);
    assert_eq!(error, None);
    assert_eq!(made, ["Foto (2)", "a (2).txt", "a (3).txt", "b.txt", "deep", "empty"]);
    assert_eq!((text(at.join("Foto/old.txt")), text(at.join("A.txt"))), ("old".into(), "mine".into()));
    assert_eq!(fs::read_dir(at.join("Foto")).unwrap().count(), 1, "nothing was mixed into the folder that was there");
    for (path, was) in [("Foto (2)/new.txt", "Foto/new.txt"), ("Foto (2)/two.txt", "foto/two.txt"), ("a (2).txt", "a.txt"), ("deep/er/c.txt", "deep/er/c.txt")] {
        assert_eq!(text(at.join(path)), was);
    }
    assert!(at.join("empty").is_dir());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn the_folder_has_the_name_of_the_archive() {
    let d = tmp("folder");
    let (two, one, other) = (d.join("two.things.zip"), d.join("Foto.zip"), d.join("Foto (1).zip"));
    pack(&two, &["x.txt", "y/z.txt"]);
    pack(&one, &["foto/", "foto/1.txt", "foto/sub/2.txt"]);
    pack(&other, &["foto/1.txt"]);
    assert_eq!(run(std::slice::from_ref(&two), &d, To::Folder), (vec!["two.things".into()], None));
    assert_eq!(text(d.join("two.things/y/z.txt")), "y/z.txt");
    assert_eq!(run(std::slice::from_ref(&two), &d, To::Folder).0, ["two.things (2)"]);
    // it is in a folder with that name already: not one inside the other
    assert_eq!(run(std::slice::from_ref(&one), &d, To::Folder).0, ["foto"]);
    assert_eq!(text(d.join("foto/sub/2.txt")), "foto/sub/2.txt");
    assert_eq!(run(std::slice::from_ref(&one), &d, To::Folder).0, ["foto (2)"]);
    assert_eq!(run(std::slice::from_ref(&other), &d, To::Folder).0, ["Foto (1)"]);
    assert_eq!(text(d.join("Foto (1)/foto/1.txt")), "foto/1.txt");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn chosen_things_of_an_open_archive() {
    let d = tmp("chosen");
    let z = d.join("o.zip");
    pack(&z, &["top.txt", "dir/a.txt", "dir/sub/b.txt", "dir/sub/c/d.txt"]);
    let take = |names: &[&str], to| {
        let a = Unpack { file: z.clone(), names: names.iter().map(|n| n.to_string()).collect(), dir: d.clone() };
        assert!(matches!(extract_now(&[a], to, &Progress::new(String::new())), Ok(JobProduct::Undo(_))));
    };
    take(&["dir/sub", "top.txt"], To::Here);
    assert_eq!((text(d.join("sub/b.txt")), text(d.join("sub/c/d.txt")), text(d.join("top.txt"))), ("dir/sub/b.txt".into(), "dir/sub/c/d.txt".into(), "top.txt".into()));
    take(&["dir/a.txt"], To::Folder);
    assert_eq!(text(d.join("o/a.txt")), "dir/a.txt");
    assert_eq!(fs::read_dir(d.join("o")).unwrap().count(), 1);
    let _ = fs::remove_dir_all(&d);
}

/// Sets bits of a field in every header of a ZIP; `at` counts from the central header, the local one has it 2 bytes earlier.
fn patch(zip: &Path, at: usize, bits: u8) {
    let mut b = fs::read(zip).unwrap();
    for i in 0..b.len() - 4 {
        if b[i..i + 4] == [b'P', b'K', 1, 2] { b[i + at] |= bits; }
        if b[i..i + 4] == [b'P', b'K', 3, 4] { b[i + at - 2] |= bits; }
    }
    fs::write(zip, b).unwrap();
}

#[test]
fn what_cannot_be_unpacked_leaves_nothing_and_does_not_stop_the_others() {
    let d = tmp("refused");
    let at = d.join("at");
    fs::create_dir_all(&at).unwrap();
    let [locked, odd, slip, good] = ["locked", "odd", "slip", "good"].map(|n| d.join(format!("{n}.zip")));
    pack(&locked, &["first/", "a.txt"]);
    patch(&locked, 8, 1); // encrypted
    pack(&odd, &["a.txt"]);
    patch(&odd, 10, 9); // deflate64
    pack(&slip, &["fine.txt", "../evil.txt"]);
    pack(&good, &["ok.txt"]);
    for (bad, why) in [(&locked, "паролем"), (&odd, "9"), (&slip, "за пределы")] {
        for to in [To::Here, To::Folder] {
            let (made, error) = run(std::slice::from_ref(bad), &at, to);
            assert!(made.is_empty() && error.as_ref().is_some_and(|e| e.contains(why)), "{error:?}");
            assert_eq!(fs::read_dir(&at).unwrap().count(), 0, "{}", bad.display());
        }
    }
    assert!(!d.join("evil.txt").exists());
    let (made, error) = run(&[locked, good], &at, To::Here);
    assert_eq!(made, ["ok.txt"]);
    assert!(error.unwrap().contains("locked.zip"));
    let _ = fs::remove_dir_all(&d);
}

/// The smallest 7z there is: "x" in the file "a", with this number for the method.
fn seven(method: &[u8]) -> Vec<u8> {
    let mut list = vec![1, 4, 6, 0, 1, 9, 1, 0, 7, 11, 1, 0, 1, method.len() as u8];
    list.extend(method);
    list.extend([12, 1, 0, 8, 0, 0, 5, 1, 17, 5, 0, b'a', 0, 0, 0, 0, 0]);
    let mut start = 1u64.to_le_bytes().to_vec(); // the list comes after the one byte of data
    start.extend((list.len() as u64).to_le_bytes());
    start.extend(zipx::crc32(0, &list).to_le_bytes());
    [&b"7z\xBC\xAF\x27\x1C\0\x04"[..], &zipx::crc32(0, &start).to_le_bytes(), &start, b"x", &list].concat()
}

#[test]
fn a_7z_that_winy_cannot_read_leaves_nothing() {
    let d = tmp("7z-method");
    let (z, at) = (d.join("t.7z"), d.join("at"));
    fs::create_dir_all(&at).unwrap();
    for (method, why) in [(&[4, 0xF7, 0x11, 1][..], "ZSTD"), (&[4, 1, 9], "не поддерживается"), (&[6, 0xF1, 7, 1], "паролем")] {
        fs::write(&z, seven(method)).unwrap();
        for to in [To::Here, To::Folder] {
            let (made, error) = run(std::slice::from_ref(&z), &at, to);
            assert!(made.is_empty() && error.as_ref().is_some_and(|e| e.contains(why)), "{made:?} {error:?}");
            assert_eq!(fs::read_dir(&at).unwrap().count(), 0, "{why}");
        }
    }
    fs::write(&z, seven(&[0])).unwrap(); // the same file, only stored: it is the method that was refused
    assert_eq!(run(std::slice::from_ref(&z), &at, To::Folder), (vec!["t".into()], None));
    assert_eq!(text(at.join("t/a")), "x");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn an_archive_in_an_archive_belongs_next_to_the_outer_one() {
    let d = tmp("nested");
    let (outer, middle, inner) = (d.join("outer.zip"), d.join("middle.zip"), d.join("inner.zip"));
    pack(&inner, &["a.txt"]);
    for (zip, held) in [(&middle, &inner), (&outer, &middle)] {
        let mut w = zipx::Writer::new(fs::File::create(zip).unwrap());
        w.add_prepared(zipx::prepare(held.file_name().unwrap().to_string_lossy().into_owned(), held).unwrap()).unwrap();
        w.finish().unwrap();
    }
    let took = |arc: &Path, name: &str| crate::materialize(arc, &[name.to_string()]).unwrap().remove(0);
    let two = took(&outer, "middle.zip");
    let three = took(&two, "inner.zip");
    for p in [&outer, &two, &three] { assert_eq!(crate::archive_folder(p), d, "{}", p.display()); }
    for p in [two, three] { // what the program would clean up a day later
        let own = p.parent().unwrap();
        let _ = fs::remove_file(own.with_extension("done"));
        let _ = fs::remove_dir_all(own);
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_damaged_archive_says_so_and_names_what_came_out() {
    let d = tmp("damaged");
    let z = d.join("half.zip");
    pack(&z, &["one.txt", "two.txt"]);
    let mut b = fs::read(&z).unwrap();
    let at = b.windows(7).position(|w| w == b"two.txt").unwrap() + 7; // the data comes after the name
    b[at] ^= 0x55;
    fs::write(&z, b).unwrap();
    let (made, error) = run(std::slice::from_ref(&z), &d, To::Here);
    assert_eq!(made[0], "one.txt");
    assert!(error.unwrap().contains("two.txt"));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn cancelling_takes_back_what_was_written() {
    let d = tmp("cancel");
    let (z, at) = (d.join("big.zip"), d.join("at"));
    fs::create_dir_all(&at).unwrap();
    fs::write(at.join("big.bin"), "mine").unwrap();
    fs::create_dir(d.join("src")).unwrap();
    fs::write(d.join("src/big.bin"), vec![7u8; 96 << 20]).unwrap();
    fs::write(d.join("src/a.txt"), "first").unwrap();
    zip_now(&[d.join("src/a.txt"), d.join("src/big.bin")], &z, &Progress::new(String::new())).unwrap();
    let p = Progress::new(String::new());
    let stop = std::thread::spawn({
        let p = p.clone();
        move || { while p.bytes.load(Relaxed) < 1000 { std::thread::yield_now(); } p.cancel.store(true, Relaxed); }
    });
    let r = extract_now(&[Unpack { file: z, names: vec![], dir: at.clone() }], To::Here, &p);
    stop.join().unwrap();
    assert!(matches!(r, Ok(JobProduct::None)));
    assert_eq!(fs::read_dir(&at).unwrap().count(), 1);
    assert_eq!(text(at.join("big.bin")), "mine");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_7z_follows_the_same_rules() {
    let d = tmp("7z");
    fs::create_dir_all(d.join("src/Foto/sub")).unwrap();
    fs::write(d.join("src/Foto/sub/a.txt"), "a").unwrap();
    fs::write(d.join("src/Foto/empty.txt"), "").unwrap();
    let z = d.join("Foto.7z");
    sevenz_rust2::compress_to_path(d.join("src"), &z).unwrap();
    for (to, want) in [(To::Here, "Foto"), (To::Folder, "Foto (2)"), (To::Here, "Foto (3)")] {
        assert_eq!(run(std::slice::from_ref(&z), &d, to), (vec![want.into()], None));
        assert_eq!(text(d.join(want).join("sub/a.txt")), "a");
        assert!(d.join(want).join("empty.txt").is_file());
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn the_mark_of_the_internet_goes_along() {
    let d = tmp("mark");
    fs::create_dir(d.join("src")).unwrap();
    fs::write(d.join("src/tool.exe"), "MZ").unwrap();
    let then = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_500_000_000);
    fs::OpenOptions::new().write(true).open(d.join("src/tool.exe")).unwrap().set_modified(then).unwrap();
    let (z, s) = (d.join("web.zip"), d.join("web.7z"));
    zip_now(&[d.join("src")], &z, &Progress::new(String::new())).unwrap();
    sevenz_rust2::compress_to_path(d.join("src"), &s).unwrap();
    let stream = |p: &Path| PathBuf::from(format!("{}:Zone.Identifier", p.display()));
    for a in [&z, &s] {
        let plain = PathBuf::from(format!("{}-plain", a.display()));
        extract_one(a, &plain).unwrap();
        fs::write(stream(a), "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://example.com/secret?token=1\r\n").unwrap();
        let marked = PathBuf::from(format!("{}-marked", a.display()));
        extract_one(a, &marked).unwrap();
        let exe = |root: &Path| [root.join("src/tool.exe"), root.join("tool.exe")].into_iter().find(|p| p.is_file()).unwrap();
        assert!(fs::read(stream(&exe(&plain))).is_err(), "no mark of its own");
        assert_eq!(text(stream(&exe(&marked))), "[ZoneTransfer]\r\nZoneId=3\r\n", "the zone, not the address");
        assert_eq!(fs::metadata(exe(&marked)).unwrap().modified().unwrap(), then, "{}", a.display());
    }
    let _ = fs::remove_dir_all(&d);
}
