//! Taking things out of archives: straight into the folder ("Extract here"), or into a new folder with the archive's name.
//! Nobody is asked where to: another place is in Windows' own "Extract all", in the long menu.
use super::*;
use jobs::{To, Unpack};

pub(crate) const MENU_EXTRACT_TO: u32 = 0x9024;

fn here_label() -> &'static str {
    t!("Извлечь сюда", "Extract here", ja: "ここに展開", pt: "Extrair aqui", zh: "解压到此处", cs: "Extrahovat sem", es: "Extraer aquí", de: "Hier entpacken", fr: "Extraire ici", tr: "Buraya çıkar", tw: "解壓縮至此處", ko: "여기에 압축 풀기", uk: "Розпакувати сюди", id: "Ekstrak di sini")
}

/// The label names the new folder when there is one.
fn folder_label(archives: &[PathBuf]) -> String {
    let [one] = archives else {
        return t!("Извлечь каждый в свою папку", "Extract each to its own folder", ja: "それぞれのフォルダーに展開", pt: "Extrair cada um em sua pasta", zh: "分别解压到各自的文件夹", cs: "Extrahovat každý do vlastní složky", es: "Extraer cada uno en su carpeta", de: "Jeweils in einen eigenen Ordner entpacken", fr: "Extraire chacun dans son dossier", tr: "Her birini kendi klasörüne çıkar", tw: "分別解壓縮至各自的資料夾", ko: "각각의 폴더에 압축 풀기", uk: "Розпакувати кожен у свою теку", id: "Ekstrak ke folder masing-masing").into();
    };
    let name = short(&jobs::folder_name(one));
    tf!("Извлечь в папку «{name}»", "Extract to folder \u{201C}{name}\u{201D}", ja: "フォルダー「{name}」に展開", pt: "Extrair para a pasta \u{201C}{name}\u{201D}", zh: "解压到文件夹「{name}」", cs: "Extrahovat do složky \u{201E}{name}\u{201C}", es: "Extraer en la carpeta «{name}»", de: "In den Ordner \u{201E}{name}\u{201C} entpacken", fr: "Extraire dans le dossier « {name} »", tr: "\u{201C}{name}\u{201D} klasörüne çıkar", tw: "解壓縮至資料夾「{name}」", ko: "\u{201C}{name}\u{201D} 폴더에 압축 풀기", uk: "Розпакувати в теку «{name}»", id: "Ekstrak ke folder \u{201C}{name}\u{201D}")
}

/// A long name would make the whole menu as wide as itself.
fn short(name: &str) -> String {
    if name.chars().count() <= 40 { return name.into(); }
    name.chars().take(38).chain(['\u{2026}']).collect()
}

/// The two entries for the selected archives; none when something else is selected too.
pub(super) fn unpack_labels(paths: &[PathBuf]) -> Option<(&'static str, String)> {
    (!paths.is_empty() && paths.iter().all(|p| p.is_file() && jobs::is_archive(p))).then(|| (here_label(), folder_label(paths)))
}

pub(super) fn unpack_all(h: HWND, archives: Vec<(PathBuf, PathBuf)>, to: To) {
    jobs::extract(h as isize, archives.into_iter().map(|(file, dir)| Unpack { file, names: vec![], dir }).collect(), to);
}

thread_local! { static OPEN: RefCell<Vec<(PathBuf, PathBuf)>> = const { RefCell::new(Vec::new()) }; } // the archives that `unpack_open` works on, and where to

/// Out of an archive that is open like a folder, next to it.
fn unpack_open(h: HWND, file: PathBuf, names: Vec<String>, to: To) {
    let (arc, dir) = (file.clone(), archive_folder(&file));
    if jobs::extract(h as isize, vec![Unpack { file, names, dir: dir.clone() }], to) { OPEN.with_borrow_mut(|o| { o.retain(|(a, _)| *a != arc); o.push((arc, dir)); }); }
}

/// The archive that is on screen like a folder, and the folder in it.
fn on_screen() -> Option<(PathBuf, String)> { if ui::searching() { None } else { zipx::split_zip(&cur_dir()) } }

/// The menu for rows inside a zip. They are no shell items, so this is a small menu of our own.
pub(crate) fn zip_menu(h: HWND, paths: &[PathBuf], at: Option<POINT>) {
    let Some((arc, names)) = zip_names(paths) else { return };
    let id = unsafe {
        let m = CreatePopupMenu();
        if paths.len() == 1 {
            menu::item(m, 1, "\u{E8E5}", t!("Открыть", "Open", ja: "開く", pt: "Abrir", zh: "打开", es: "Abrir", de: "Öffnen", fr: "Ouvrir", tr: "Aç", tw: "開啟", ko: "열기", uk: "Відкрити", id: "Buka"), false);
        }
        menu::item(m, 2, "\u{E8C8}", t!("Копировать", "Copy", ja: "コピー", pt: "Copiar", zh: "复制", es: "Copia", de: "Kopieren", fr: "Copie", tr: "Kopyala", tw: "複製", uk: "Копіювати", id: "Salin"), false);
        menu::sep(m);
        unpack_rows(m, &arc);
        menu::track_at(h, m, at)
    };
    match id {
        1 => if let [p] = paths {
            let is_dir = ST.with_borrow(|st| st.rows.iter().any(|r| r.dir && crate::exact::row_path(&st.dir, &r.name) == *p));
            unsafe { activate(h, p.clone(), is_dir) };
        },
        2 => match materialize(&arc, &names) {
            Ok(v) => if let Err(e) = sh::clip_set(h, &v, false) { warn(h, &e.message()) },
            Err(e) => warn(h, &e),
        },
        HERE_ROW => unpack_open(h, arc, names, To::Here),
        FOLDER_ROW => unpack_open(h, arc, names, To::Folder),
        _ => {}
    }
}

const HERE_ROW: i32 = 65; // free in the folder menu (`bg_menu`) too
const FOLDER_ROW: i32 = 66;

unsafe fn unpack_rows(m: HMENU, arc: &Path) {
    unsafe {
        menu::item(m, HERE_ROW as usize, "\u{E896}", here_label(), false);
        menu::item(m, FOLDER_ROW as usize, "\u{E8F4}", &folder_label(&[arc.to_path_buf()]), false);
    }
}

/// On top of the menu of the empty space while an archive is open: all that is on screen.
pub(crate) unsafe fn add_unpack_rows(m: HMENU) {
    let Some((arc, _)) = on_screen() else { return };
    unsafe {
        unpack_rows(m, &arc);
        menu::sep(m);
    }
}

pub(crate) fn run_unpack_row(h: HWND, id: i32) -> bool {
    let to = match id { HERE_ROW => To::Here, FOLDER_ROW => To::Folder, _ => return false };
    let Some((arc, inner)) = on_screen() else { return false };
    if inner.is_empty() { unpack_open(h, arc, vec![], to); return true; }
    // what is in the folder, not the folder: as if all of it was selected
    let names: Vec<String> = zipx::list_dir(&arc, &inner).unwrap_or_default().into_iter().map(|i| format!("{inner}/{}", i.name)).collect();
    if !names.is_empty() { unpack_open(h, arc, names, to); } // no names would mean the whole archive
    true
}

/// What came out is selected in its folder, also when the archive itself was on screen: otherwise it would seem that nothing happened.
/// `kept`: the person has selected something else in the meantime.
pub(crate) fn show_unpacked(h: HWND, new: &[PathBuf], kept: bool) {
    let Some(dir) = new.first().and_then(|p| p.parent()) else { return };
    if desk() || ui::searching() { return; }
    let shown = on_screen().map(|(arc, _)| arc);
    let inside = OPEN.with_borrow_mut(|o| o.iter().position(|(arc, to)| to == dir && Some(arc) == shown.as_ref()).map(|i| o.remove(i))).is_some();
    if inside { load(h, dir.to_path_buf()); }
    if inside || !kept { select_new(new); }
}

#[cfg(test)]
#[test]
fn the_label_names_the_folder() {
    let p = |s: &str| PathBuf::from(format!(r"C:\x\{s}"));
    assert_eq!(folder_label(&[p("Foto & video.zip")]), "Извлечь в папку «Foto & video»");
    assert_eq!(folder_label(&[p("a.zip"), p("b.7z")]), "Извлечь каждый в свою папку");
    let long = folder_label(&[p(&format!("{}.zip", "é".repeat(200)))]);
    assert!(long.ends_with("é…»") && long.chars().count() < 60, "{long}");
    assert_eq!(jobs::folder_name(&p("backup. .zip")), "backup", "Windows would drop the dot and the space");
    assert_eq!(jobs::folder_name(&p("v1.2.7z")), "v1.2");
}
