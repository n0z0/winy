use super::*;
use super::super::wintools_links::{self, OLD_NOTEPAD, WT_LINKS};
use winy_common::assoc::{self, STORE_NOTEPAD_MENU, TEXT_MORE, WT_REPLACES, WT_TYPES};

pub(crate) fn wt_dir() -> PathBuf {
    program_files().join("wintools")
}

fn ifeo(exe: &str) -> String {
    format!(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\{exe}")
}

fn wt_redirected(key: &str) -> bool {
    reg_str(key, "Debugger").is_some_and(|d| d.to_lowercase().contains("wintools.exe"))
}

/// IFEO Debugger, as for Task Manager: the system files stay untouched. Another program's Debugger is left alone.
/// Each by itself: a security program may guard one of them, and the tools work from the Start menu without it.
fn wt_redirect() {
    let exe = format!("\"{}\"", wt_dir().join("wintools.exe").display());
    for name in WT_REPLACES {
        let key = ifeo(name);
        if reg_str(&key, "Debugger").is_some() && !wt_redirected(&key) {
            soft(name, Err(tf!("уже заменён другой программой, не трогаю", "already replaced by another program, left alone", es: "ya reemplazado por otro programa, se deja como está", tw: "已由其他程式取代，保持不變", uk: "уже замінено іншою програмою, не чіпаю", id: "sudah diganti program lain, dibiarkan apa adanya")));
            continue;
        }
        soft(&tf!("{name} из Windows не заменён, программа Winy есть в меню Пуск", "{name} of Windows is not replaced, Winy's own is in the Start menu", ja: "Windows の {name} は置き換えられていません。Winy のプログラムはスタート メニューにあります", pt: "{name} do Windows não foi substituído, o da Winy está no menu Iniciar", zh: "Windows 的 {name} 未被替换，Winy 的程序在“开始”菜单中", es: "{name} de Windows no se reemplazó, el de Winy está en el menú Inicio", de: "{name} von Windows ist nicht ersetzt, das Programm von Winy steht im Startmenü", fr: "{name} de Windows n’est pas remplacé, celui de Winy est dans le menu Démarrer", tr: "Windows'un {name} programı değiştirilmedi, Winy'ninki Başlat menüsünde", tw: "Windows 的 {name} 未被取代，Winy 的程式在「開始」功能表中", ko: "Windows의 {name}은(는) 바뀌지 않았고, Winy 프로그램은 시작 메뉴에 있습니다", uk: "{name} з Windows не замінено, програма Winy є в меню Пуск", id: "{name} bawaan Windows belum diganti, milik Winy ada di menu Start"), wt_redirect_one(&key, &exe));
    }
}

fn wt_redirect_one(key: &str, exe: &str) -> Result<(), String> {
    run("reg", &["add", key, "/v", "Debugger", "/t", "REG_SZ", "/d", exe, "/f"])?;
    // Windows 11 filters notepad.exe to its Store app, which skips the Debugger above
    if reg_dword(key, "UseFilter") == Some(1) {
        run("reg", &["add", key, "/v", "WinyUseFilter", "/t", "REG_DWORD", "/d", "1", "/f"])?;
        run("reg", &["add", key, "/v", "UseFilter", "/t", "REG_DWORD", "/d", "0", "/f"])?;
    }
    Ok(())
}

fn wt_restore() -> Result<(), String> {
    for name in WT_REPLACES {
        let key = ifeo(name);
        if wt_redirected(&key) {
            run("reg", &["delete", &key, "/v", "Debugger", "/f"])?;
        }
        if reg_dword(&key, "WinyUseFilter") == Some(1) {
            run("reg", &["add", &key, "/v", "UseFilter", "/t", "REG_DWORD", "/d", "1", "/f"])?;
            run("reg", &["delete", &key, "/v", "WinyUseFilter", "/f"])?;
        }
    }
    Ok(())
}

/// Shortcuts to make (`remove` = false) or to take away: the tool's position, the names it may have now, and `remove`.
type Link<'a> = (usize, Vec<&'a str>, bool);

/// All of them in one PowerShell: starting it takes seconds on a slow PC, a shortcut takes none. One that fails does not stop the rest.
fn wt_run_links(links: &[Link]) {
    if links.is_empty() {
        return;
    }
    let quote = |s: &str| format!("'{}'", s.replace('\'', "''"));
    let menu = start_lnk("").display().to_string();
    let menu = menu.trim_end_matches(".lnk");
    let mut script = format!("$one = {{\n{}\n}}\n$menu = {}; $exe = {}; $bad = @()\n",
        include_str!("../wintools-link.ps1"), quote(menu), quote(&wt_dir().join("wintools.exe").display().to_string()));
    for (i, names, remove) in links {
        let (ru, en, tool) = WT_LINKS[*i];
        let preferred = quote(i18n::tables::extra(en, t!(ru, en)));
        let names = names.iter().map(|n| quote(n)).collect::<Vec<_>>().join(",");
        script.push_str(&format!("try {{ & $one $exe '{tool}' {i} ($menu + {preferred} + '.lnk') @({names} | ForEach-Object {{ $menu + $_ + '.lnk' }}) ${remove} }} catch {{ $bad += '{en}: ' + $_.Exception.Message }}\n"));
    }
    script.push_str("$bad -join '; '"); // said, not failed with: an error would put the whole script into the log
    let said = out("powershell", &["-NoProfile", "-NonInteractive", "-Command", &script]);
    soft("Start", said.and_then(|bad| if bad.trim().is_empty() { Ok(()) } else { Err(bad.trim().to_string()) }));
}

fn wt_links(remove: bool) {
    let mut links: Vec<Link> = vec![];
    if OLD_NOTEPAD.iter().any(|n| start_lnk(n).is_file()) {
        links.push((0, OLD_NOTEPAD.to_vec(), true));
    }
    links.extend(WT_LINKS.into_iter().enumerate().map(|(i, (ru, en, _))| (i, wintools_links::names(ru, en), remove)));
    wt_run_links(&links);
}

const GIVEN: &str = r"HKLM\SOFTWARE\Winy\wintools"; // value "Links"; the key goes with the uninstall

fn wt_links_given() {
    soft("Links", run("reg", &["add", GIVEN, "/v", "Links", "/d", &wintools_links::given(), "/f"]));
}

/// Shortcuts, then Windows' own programs are redirected to ours.
pub(crate) fn wt_install() -> Result<(), String> {
    tool_install("wintools.exe", &wt_dir(), None)?;
    wt_links(false);
    wt_links_given();
    soft("Open with", wt_open_with());
    soft("Edit in Winypad", wt_menu());
    wt_redirect();
    Ok(())
}

/// The types a tool is offered for.
fn all_types(tool: &str, exts: &'static [&'static str]) -> impl Iterator<Item = &'static str> {
    let more: &[&str] = if tool == "notepad" { &TEXT_MORE } else { &[] };
    exts.iter().chain(more).copied()
}

/// An install from before Winypad was offered for more than plain text, or before each tool had its own name in "Open with".
fn types_missing() -> bool {
    let last = format!(".{}", TEXT_MORE[TEXT_MORE.len() - 1]); // written last
    reg_str(r"HKLM\SOFTWARE\Winy\wintools\notepad\Capabilities\FileAssociations", &last).is_none()
        || WT_TYPES.iter().any(|t| reg_str(&format!(r"HKLM\SOFTWARE\Classes\{}\Application", t.0), "ApplicationName").is_none())
}

/// "Open with" and Default apps entries; Windows lets only the user pick the default.
fn wt_open_with() -> Result<(), String> {
    let exe = wt_dir().join("wintools.exe").display().to_string();
    // some two hundred values: written here, a reg.exe for each took longer than all the rest
    let add = |key: &str, name: Option<&str>, data: &str| {
        let bytes: Vec<u8> = data.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        winy_common::reg::set_value(key, name.unwrap_or_default(), 1, &bytes).map_err(|code| format!("{key}: {}", std::io::Error::from_raw_os_error(code as i32)))
    };
    for (prog, app, tool, what, exts) in WT_TYPES {
        let what = i18n::tables::extra(what, what);
        add(&format!(r"HKLM\SOFTWARE\Classes\{prog}"), None, what)?;
        add(&format!(r"HKLM\SOFTWARE\Classes\{prog}\shell\open\command"), None, &format!("\"{exe}\" {tool} \"%1\""))?;
        // one exe holds all the tools: without these Windows calls each of them "wintools.exe" and shows Winypad's icon
        let icon = format!("{exe},{}", WT_LINKS.iter().position(|l| l.2 == tool).unwrap_or(0));
        add(&format!(r"HKLM\SOFTWARE\Classes\{prog}\DefaultIcon"), None, &icon)?;
        add(&format!(r"HKLM\SOFTWARE\Classes\{prog}\shell\open"), Some("FriendlyAppName"), app)?;
        add(&format!(r"HKLM\SOFTWARE\Classes\{prog}\Application"), Some("ApplicationIcon"), &icon)?;
        add(&format!(r"HKLM\SOFTWARE\Classes\{prog}\Application"), Some("ApplicationName"), app)?;
        let caps = format!(r"SOFTWARE\Winy\wintools\{tool}\Capabilities");
        add(&format!(r"HKLM\{caps}"), Some("ApplicationName"), i18n::tables::extra(app, app))?;
        add(&format!(r"HKLM\{caps}"), Some("ApplicationDescription"), what)?;
        for e in all_types(tool, exts) {
            add(&format!(r"HKLM\{caps}\FileAssociations"), Some(&format!(".{e}")), prog)?;
            add(&format!(r"HKLM\SOFTWARE\Classes\.{e}\OpenWithProgids"), Some(prog), "")?;
        }
        add(r"HKLM\SOFTWARE\RegisteredApplications", Some(app), &caps)?;
    }
    if reg_str(REGISTERED, OLD_APP).is_some() {
        run("reg", &["delete", REGISTERED, "/v", OLD_APP, "/f"])?;
    }
    Ok(())
}

const REGISTERED: &str = r"HKLM\SOFTWARE\RegisteredApplications";
const OLD_APP: &str = "Winy Notepad"; // the name of Winypad up to v0.8.25
const MENU: &str = r"HKLM\SOFTWARE\Classes\*\shell\WinyNotepad";
const BLOCKED: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Shell Extensions\Blocked";
const OURS: &str = "WinyNotepad"; // the data of our value there: a block somebody else set stays when Winy goes

/// The right-click menu of a file: ours in, the one of the Store's Notepad out.
fn wt_menu() -> Result<(), String> {
    let exe = wt_dir().join("wintools.exe").display().to_string();
    let command = format!("\"{exe}\" notepad \"%1\"");
    run("reg", &["add", MENU, "/v", "MUIVerb", "/d", assoc::edit_label(), "/f"])?;
    run("reg", &["add", MENU, "/v", "Icon", "/d", &format!("{exe},0"), "/f"])?;
    run("reg", &["add", MENU, "/v", "MultiSelectModel", "/d", "Single", "/f"])?;
    run("reg", &["add", &format!(r"{MENU}\command"), "/ve", "/d", &command, "/f"])?;
    if reg_str(BLOCKED, STORE_NOTEPAD_MENU).is_none() {
        run("reg", &["add", BLOCKED, "/v", STORE_NOTEPAD_MENU, "/d", OURS, "/f"])?;
    }
    Ok(())
}

/// The updater changes programs only: an install from before Winypad had its name and its place in the menu gets both here,
/// and a tool that came later (Winy PDF, the clock) its shortcut, once.
pub(crate) fn wt_update() {
    if !wt_dir().join("wintools.exe").is_file() {
        return;
    }
    soft("Edit in Winypad", wt_menu());
    let given = reg_str(GIVEN, "Links");
    let late = wintools_links::not_given(given.as_deref());
    let new: Vec<&str> = WT_TYPES.iter().filter(|t| reg_str(REGISTERED, t.1).is_none()).map(|t| t.2).collect();
    if !new.is_empty() || types_missing() || reg_str(REGISTERED, OLD_APP).is_some() {
        soft("Open with", wt_open_with());
    }
    let links: Vec<Link> = WT_LINKS.into_iter().enumerate().filter(|(_, l)| new.contains(&l.2) || late.contains(&l.2))
        .map(|(i, (ru, en, _))| (i, wintools_links::names(ru, en), false)).collect();
    wt_run_links(&links);
    if !late.is_empty() {
        wt_links_given();
    }
    if OLD_NOTEPAD.iter().any(|n| start_lnk(n).is_file()) {
        wt_links(false);
    }
}

fn wt_menu_remove() {
    let _ = run("reg", &["delete", MENU, "/f"]);
    if reg_str(BLOCKED, STORE_NOTEPAD_MENU).as_deref() == Some(OURS) {
        let _ = run("reg", &["delete", BLOCKED, "/v", STORE_NOTEPAD_MENU, "/f"]);
    }
}

fn wt_open_without() {
    for (prog, app, tool, _, exts) in WT_TYPES {
        for e in all_types(tool, exts) {
            let _ = winy_common::reg::delete_value(&format!(r"HKLM\SOFTWARE\Classes\.{e}\OpenWithProgids"), prog);
        }
        let _ = run("reg", &["delete", r"HKLM\SOFTWARE\RegisteredApplications", "/v", app, "/f"]);
        let _ = run("reg", &["delete", &format!(r"HKLM\SOFTWARE\Classes\{prog}"), "/f"]);
    }
    let _ = run("reg", &["delete", REGISTERED, "/v", OLD_APP, "/f"]);
    let _ = run("reg", &["delete", r"HKLM\SOFTWARE\Winy\wintools", "/f"]);
}

pub(crate) fn wt_uninstall() -> Result<(), String> {
    wt_restore()?; // first: with the exe gone, Notepad and the rest would not start at all
    wt_links(true);
    wt_open_without();
    wt_menu_remove();
    tool_remove("wintools.exe", &wt_dir(), None);
    Ok(())
}
