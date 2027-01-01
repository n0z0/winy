//! Traps that need the person's own hand. A web page ("prove you are human") tells somebody to press Win+R and paste a line that
//! it has put on the clipboard: that line fetches a program and runs it (ClickFix, FileFix). A shortcut file does the same behind
//! a harmless icon, or makes Windows sign in to a stranger's server just to draw that icon (CVE-2025-9491, CVE-2026-32202).
//! Winy's Run box, address bar, file manager and Task Manager ask here before they start something.
use std::path::Path;

mod encoded;
pub use encoded::{Encoded, disguised, encoded, visible};

/// Programs that fetch and run what an address names.
const FETCHERS: [&str; 14] = ["mshta", "regsvr32", "msiexec", "rundll32", "wscript", "cscript", "certutil", "bitsadmin", "curl", "wget", "installutil", "msbuild", "regasm", "hh"];
/// PowerShell's own ways to get something from outside or out of a disguise, as words and as parts of a longer name.
const WORDS: [&str; 6] = ["iex", "iwr", "irm", "gcb", "curl", "wget"];
const PARTS: [&str; 11] = ["invoke-expression", "invoke-webrequest", "invoke-restmethod", "downloadstring", "downloadfile", "downloaddata", "webclient", "httpclient", "frombase64string", "bitstransfer", "get-clipboard"];
/// What a fake check writes behind the command, to be the only part that fits into the box.
const LURES: [&str; 5] = ["captcha", "robot", "cloudflare", "verification", "human"];

/// The servers of "\\server\..." anywhere, but not "\\?\", "\\.\" and a doubled backslash after a drive ("c:\\a").
fn servers(s: &str) -> impl Iterator<Item = &str> {
    s.match_indices(r"\\").filter_map(|(i, _)| {
        let before = &s[..i];
        let drive = before.strip_suffix(':').and_then(|d| d.chars().next_back()).is_some_and(|c| c.is_ascii_alphabetic()) && !before.ends_with("file:");
        let host = host(&s[i + 2..]);
        (!before.ends_with('\\') && !drive && host.starts_with(char::is_alphanumeric) && host != "localhost").then_some(host)
    })
}

fn names_server(s: &str) -> bool { servers(s).next().is_some() }

/// The beginning of `s` that can be a server's name ("x.example@ssl@443" too).
fn host(s: &str) -> &str {
    s.split(|c: char| !(c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | '@'))).next().unwrap_or_default()
}

/// A server of the home network: a name without a dot, or a private address. A number alone is an address in disguise.
fn at_home(host: &str) -> bool {
    match host.parse::<std::net::Ipv4Addr>() {
        Ok(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        Err(_) => host.starts_with(char::is_alphabetic) && !host.contains('@') && (!host.contains('.') || host.ends_with(".local") || host.ends_with(".lan")),
    }
}

/// PowerShell takes any beginning of "-EncodedCommand", with "-", "/" or a long dash.
fn has_code(low: &str) -> bool {
    low.split_whitespace().filter_map(|w| w.strip_prefix(['-', '/', '–', '—'])).any(|w| w == "ec" || (!w.is_empty() && "encodedcommand".starts_with(w)))
}

/// Whether a command line looks like bait. `typed`: a person typed or pasted it; false: it lies in a shortcut, where programs put
/// their own unusual but honest lines.
pub fn is_bait(line: &str, typed: bool) -> bool {
    // the characters cmd and PowerShell pass over: they only hide a word from a check like this one
    let low: String = line.chars().filter(|c| !matches!(c, '^' | '"' | '\'' | '`')).collect::<String>().to_lowercase();
    let has = |list: &[&str]| low.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| list.contains(&w));
    let any = |list: &[&str]| list.iter().any(|p| low.contains(p));
    let shell = has(&["powershell", "pwsh"]);
    let fetcher = has(&FETCHERS);
    let cmd = has(&["cmd"]);
    let address = low.contains("://");
    let outside = address || names_server(&low);
    let padded = low.split(|c: char| !c.is_whitespace()).any(|gap| gap.chars().count() >= 40); // pushes the rest out of sight
    let opens_page = !typed && any(&["fileprotocolhandler", "openurl"]); // how a shortcut opens the default browser
    (shell && (has(&WORDS) || any(&PARTS) || outside || has_code(&low) || (typed && has(&["hidden"]))))
        || (fetcher && outside && !opens_page)
        || (cmd && typed && names_server(&low))
        || (cmd && has(&["finger"]) && low.contains('@'))
        || ((shell || fetcher || cmd) && (padded || (typed && any(&LURES))))
}

/// The program and the arguments a .lnk file holds, whole: Windows' own Properties cut them for years.
pub fn shortcut_line(b: &[u8]) -> Option<String> {
    let u16_at = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize);
    let u32_at = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    if u32_at(0)? != 0x4C {
        return None;
    }
    let flags = u32_at(0x14)?;
    let mut at = 0x4C;
    if flags & 1 != 0 {
        at += 2 + u16_at(at)?; // the target as a list of shell items
    }
    let info = at;
    if flags & 2 != 0 {
        at = at.checked_add(u32_at(at)? as usize)?;
    }
    let mut strings = [const { String::new() }; 4]; // name, relative path, working folder, arguments
    for (k, s) in strings.iter_mut().enumerate() {
        if flags & (4 << k) == 0 {
            continue;
        }
        let n = u16_at(at)?;
        at += 2;
        let wide = flags & 0x80 != 0;
        let end = at + if wide { n * 2 } else { n };
        let raw = b.get(at..end)?;
        *s = if wide { String::from_utf16_lossy(&raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { raw.iter().map(|&c| c as char).collect() };
        at = end;
    }
    let [_, relative, _, args] = strings;
    // the path on this PC, else the relative one, else the last name in the list of shell items
    let local = || {
        let off = (flags & 2 != 0 && u32_at(info + 8)? & 1 != 0).then(|| u32_at(info + 16))?? as usize;
        let s: String = b.get(info + off..)?.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
        (!s.is_empty()).then_some(s)
    };
    let listed = || {
        let raw = String::from_utf16_lossy(&b.get(0x4C..info)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).to_lowercase();
        let odd = String::from_utf16_lossy(&b.get(0x4D..info)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).to_lowercase();
        ["powershell", "pwsh", "cmd"].iter().chain(&FETCHERS).find(|t| raw.contains(&format!("{t}.exe")) || odd.contains(&format!("{t}.exe"))).map(|t| format!("{t}.exe"))
    };
    let program = local().or_else(|| (!relative.is_empty()).then_some(relative)).or_else(listed).unwrap_or_default();
    Some(format!("{program} {args}").trim().to_string())
}

/// Whether drawing the icon of this .lnk, .url or desktop.ini would make Windows sign in to a stranger's server: it names one
/// outside the home network.
fn stranger_inside(b: &[u8]) -> bool {
    let wide = |from: usize| String::from_utf16_lossy(&b.get(from..).unwrap_or_default().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).to_lowercase();
    let plain: String = b.iter().map(|&c| c.to_ascii_lowercase() as char).collect();
    let remote_file = |s: &str| s.match_indices("file://").map(|(i, _)| host(&s[i + 7..])).any(|h| h.starts_with(char::is_alphanumeric) && !at_home(h));
    [plain, wide(0), wide(1)].iter().any(|s| servers(s).any(|h| !at_home(h)) || remote_file(s))
}

const MOST: u64 = 1 << 20; // a shortcut is a few KB

fn small(p: &Path) -> Option<Vec<u8>> {
    std::fs::metadata(p).ok().filter(|m| m.is_file() && m.len() <= MOST)?;
    std::fs::read(p).ok()
}

/// The icon of this file or customized folder should be the plain one of its type. What already lies on a server is left alone:
/// this PC has signed in there.
pub fn icon_calls_out(p: &Path, folder: bool) -> bool {
    let there = p.to_string_lossy();
    if there.starts_with(r"\\") && !there.starts_with(r"\\?\") {
        return false;
    }
    let file = if folder { p.join("desktop.ini") } else { p.to_path_buf() };
    let kind = file.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    matches!(kind.as_str(), "lnk" | "url" | "ini") && small(&file).is_some_and(|b| stranger_inside(&b))
}

/// Asks before a line that looks like bait runs. True: go on.
pub fn allowed(owner: isize, line: &str, typed: bool) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MessageBoxW};
    if !is_bait(line, typed) {
        return true;
    }
    let shown = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = shown.chars().take(500).collect();
    let cut = if cut.len() < shown.len() { format!("{cut}…") } else { cut };
    let text = format!("{}\n\n{}\n\n{cut}\n\n{}", stop(), why(), anyway());
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe { MessageBoxW(owner as _, w(&text).as_ptr(), w("Winy").as_ptr(), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_TOPMOST | MB_SETFOREGROUND) == IDYES }
}

/// The same for a file somebody opens: only a shortcut can hold such a line.
pub fn file_allowed(owner: isize, p: &Path) -> bool {
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
        return true;
    }
    small(p).and_then(|b| shortcut_line(&b)).is_none_or(|line| allowed(owner, &line, false))
}

fn stop() -> &'static str {
    crate::t!("Стоп! Эта команда похожа на ловушку.", "Stop! This command looks like a trap.", ja: "待ってください。このコマンドは罠の可能性があります。", pt: "Pare! Este comando parece uma armadilha.", zh: "等一下！这条命令很像陷阱。", es: "¡Alto! Este comando parece una trampa.", de: "Halt! Dieser Befehl sieht nach einer Falle aus.", fr: "Stop ! Cette commande ressemble à un piège.", tr: "Dur! Bu komut bir tuzağa benziyor.", tw: "等一下！這個命令很像陷阱。", uk: "Стоп! Ця команда схожа на пастку.", cs: "Stop! Tento příkaz vypadá jako past.", ko: "잠깐! 이 명령은 함정일 수 있습니다.", id: "Berhenti! Perintah ini tampaknya jebakan.")
}

fn why() -> &'static str {
    crate::t!("Она загружает программу из сети или скрывает, что делает, и может украсть ваши пароли. Настоящие проверки «я не робот» никогда не просят вставлять команды.", "It gets a program from the network or hides what it does, and can steal your passwords. A real \"I am not a robot\" check never asks you to paste a command.", ja: "ネットワークからプログラムを取得するか、動作を隠しており、パスワードを盗むおそれがあります。本物の「私はロボットではありません」の確認が、コマンドの貼り付けを求めることはありません。", pt: "Ele busca um programa na rede ou esconde o que faz e pode roubar suas senhas. Uma verificação \"não sou um robô\" real nunca pede para colar um comando.", zh: "它会从网络获取程序或隐藏自己的行为，可能窃取你的密码。真正的“我不是机器人”验证绝不会要求你粘贴命令。", es: "Obtiene un programa de la red u oculta lo que hace, y puede robar tus contraseñas. Una comprobación «no soy un robot» real nunca pide pegar un comando.", de: "Er holt ein Programm aus dem Netz oder verbirgt, was er tut, und kann Ihre Passwörter stehlen. Eine echte „Ich bin kein Roboter“-Prüfung verlangt nie, einen Befehl einzufügen.", fr: "Elle récupère un programme sur le réseau ou cache ce qu’elle fait, et peut voler vos mots de passe. Un vrai contrôle « je ne suis pas un robot » ne demande jamais de coller une commande.", tr: "Ağdan bir program getiriyor veya ne yaptığını gizliyor; parolalarınızı çalabilir. Gerçek bir \"robot değilim\" kontrolü asla komut yapıştırmanızı istemez.", tw: "它會從網路取得程式或隱藏自己的行為，可能竊取您的密碼。真正的「我不是機器人」驗證絕不會要求您貼上命令。", uk: "Вона завантажує програму з мережі або приховує, що робить, і може викрасти ваші паролі. Справжні перевірки «я не робот» ніколи не просять вставляти команди.", cs: "Stahuje program ze sítě nebo skrývá, co dělá, a může ukrást vaše hesla. Skutečná kontrola „nejsem robot“ nikdy nechce, abyste vložili příkaz.", ko: "네트워크에서 프로그램을 가져오거나 하는 일을 숨기며, 암호를 훔칠 수 있습니다. 진짜 \"로봇이 아닙니다\" 확인은 명령을 붙여넣으라고 하지 않습니다.", id: "Perintah ini mengambil program dari internet atau menyembunyikan apa yang dilakukannya, dan bisa mencuri kata sandi Anda. Pemeriksaan \"Saya bukan robot\" yang asli tidak pernah meminta Anda menempelkan perintah.")
}

fn anyway() -> &'static str {
    crate::t!("Всё равно запустить?", "Run it anyway?", ja: "それでも実行しますか?", pt: "Executar mesmo assim?", zh: "仍要运行吗？", es: "¿Ejecutarlo de todos modos?", de: "Trotzdem ausführen?", fr: "L’exécuter quand même ?", tr: "Yine de çalıştırılsın mı?", tw: "仍要執行嗎？", uk: "Усе одно запустити?", cs: "Přesto spustit?", ko: "그래도 실행할까요?", id: "Tetap jalankan?")
}

#[cfg(test)]
#[path = "bait_tests.rs"]
mod tests;
