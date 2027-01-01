//! "What Winy noticed": the list behind the notices on the bar (`common::notices`). One line each, by day; a click opens the
//! details: who made the program, where its file is, what it runs, and what can be done about it.
use super::{ask, autoruns::{runs_command, source, tail}, *};
use std::collections::HashSet;
use winy_common::{autoruns::{Source, Start, mismatch}, notices::{self, Kind, Notice}, signature::Trust};

/// Those that show their details.
static OPEN: Mutex<Option<HashSet<u64>>> = Mutex::new(None);
/// So many new ones are open from the start.
const OPEN_FIRST: usize = 3;

pub(super) fn title() -> String {
    t!("Что заметила Winy", "What Winy noticed", ja: "Winy が検出したこと", pt: "O que o Winy notou", zh: "Winy 发现的情况", es: "Lo que Winy notó", de: "Was Winy bemerkt hat", fr: "Ce que Winy a remarqué", tr: "Winy’nin fark ettikleri", tw: "Winy 發現的情況", ko: "Winy가 발견한 것", uk: "Що помітила Winy", id: "Yang dilihat Winy").into()
}

pub(super) fn about() -> String {
    t!("Программы, которые начали запускаться сами или включили камеру и микрофон.", "Programs that began to start by themselves or used the camera and microphone.", ja: "自動で起動するようになった、またはカメラやマイクを使ったプログラム。", pt: "Programas que passaram a iniciar sozinhos ou usaram a câmera e o microfone.", zh: "开始自行启动或使用过摄像头和麦克风的程序。", es: "Programas que empezaron a iniciarse solos o usaron la cámara y el micrófono.", de: "Programme, die jetzt von selbst starten oder Kamera und Mikrofon benutzt haben.", fr: "Programmes qui démarrent désormais seuls ou ont utilisé la caméra et le micro.", tr: "Kendiliğinden başlamaya başlayan veya kamera ile mikrofonu kullanan programlar.", tw: "開始自行啟動或使用過攝影機與麥克風的程式。", ko: "스스로 시작되기 시작했거나 카메라와 마이크를 사용한 프로그램.", uk: "Програми, які почали запускатися самі або ввімкнули камеру й мікрофон.", id: "Program yang mulai berjalan sendiri atau memakai kamera dan mikrofon.").into()
}

/// The card's second line, and whether it asks for attention.
pub(super) fn summary() -> (String, bool) {
    match notices::unread().len() {
        0 => (about(), false),
        n => (tf!("Новых записей: {n}.", "{n} not looked at yet.", ja: "未確認: {n} 件。", pt: "{n} ainda não vistos.", zh: "{n} 条尚未查看。", es: "{n} sin revisar.", de: "{n} noch nicht angesehen.", fr: "{n} pas encore vus.", tr: "Henüz bakılmamış: {n}.", tw: "{n} 筆尚未查看。", ko: "아직 확인하지 않음: {n}개.", uk: "Нових записів: {n}.", id: "{n} belum dilihat."), true),
    }
}

/// How many of `unread` since that day are worth a look from the overview. Not each thing that starts by itself: then no PC was calm.
pub(super) fn to_look(unread: &[Notice], since: &str) -> usize {
    let odd = |n: &&Notice| match n.kind {
        Kind::Mismatch | Kind::Exclusion => true,
        Kind::Autorun => matches!(by(&n.by).1, Tone::Todo) || imitated(n).is_some() || back::is_back(n).is_some(),
        _ => false,
    };
    unread.iter().filter(|n| n.when.as_str() >= since).filter(odd).count()
}

pub(super) fn what(k: Kind) -> &'static str {
    match k {
        Kind::Autorun => t!("Теперь запускается само", "Now starts by itself", ja: "自動で起動するようになりました", pt: "Agora inicia sozinho", zh: "现在会自行启动", es: "Ahora se inicia solo", de: "Startet jetzt von selbst", fr: "Démarre maintenant tout seul", tr: "Artık kendiliğinden başlıyor", tw: "現在會自行啟動", ko: "이제 스스로 시작됨", uk: "Тепер запускається саме", id: "Sekarang berjalan sendiri"),
        Kind::Mismatch => mismatch::head(),
        Kind::Exclusion => winy_common::exclusions::head(),
        Kind::Camera => t!("Впервые включила камеру", "Used the camera for the first time", ja: "カメラを初めて使用", pt: "Usou a câmera pela primeira vez", zh: "首次使用摄像头", es: "Usó la cámara por primera vez", de: "Hat zum ersten Mal die Kamera benutzt", fr: "A utilisé la caméra pour la première fois", tr: "Kamerayı ilk kez kullandı", tw: "首次使用攝影機", ko: "카메라를 처음 사용함", uk: "Уперше ввімкнула камеру", id: "Memakai kamera untuk pertama kali"),
        Kind::Mic => t!("Впервые включила микрофон", "Used the microphone for the first time", ja: "マイクを初めて使用", pt: "Usou o microfone pela primeira vez", zh: "首次使用麦克风", es: "Usó el micrófono por primera vez", de: "Hat zum ersten Mal das Mikrofon benutzt", fr: "A utilisé le micro pour la première fois", tr: "Mikrofonu ilk kez kullandı", tw: "首次使用麥克風", ko: "마이크를 처음 사용함", uk: "Уперше ввімкнула мікрофон", id: "Memakai mikrofon untuk pertama kali"),
        Kind::Usage => t!("Отправила данные об использовании", "Sent usage data", ja: "利用データを送信しました", pt: "Enviou dados de uso", zh: "发送了使用数据", es: "Envió datos de uso", de: "Hat Nutzungsdaten gesendet", fr: "A envoyé des données d’utilisation", tr: "Kullanım verisi gönderdi", tw: "傳送了使用資料", ko: "사용 데이터를 보냄", uk: "Надіслала дані про використання", id: "Mengirim data penggunaan"),
        Kind::Upload => t!("Отправка файла на сайт, где его может прочитать кто угодно", "A file upload to a site where anyone can read it", ja: "誰でも読めるサイトへのファイルのアップロード", pt: "Envio de arquivo a um site onde qualquer um pode lê-lo", zh: "向任何人都能读取的网站上传文件", es: "Subida de un archivo a un sitio donde cualquiera puede leerlo", de: "Datei-Upload auf eine Seite, auf der sie jeder lesen kann", fr: "Envoi d’un fichier vers un site où tout le monde peut le lire", tr: "Herkesin okuyabildiği bir siteye dosya yükleme", tw: "將檔案上傳到任何人都能讀取的網站", ko: "누구나 읽을 수 있는 사이트에 파일 업로드", uk: "Надсилання файлу на сайт, де його може прочитати будь-хто", id: "Berkas diunggah ke situs yang bisa dibaca siapa saja"),
    }
}

/// Who made it. A valid signature proves that and nothing else, so it is not good news by itself, whoever it is from.
pub(super) fn by(code: &str) -> (String, Tone) {
    match code {
        "" => (Trust::Unknown.text(), Tone::Off),
        "winy" => ("Winy".into(), Tone::Good),
        "tool" => (runs_command(), Tone::Todo),
        code => {
            let trust = Trust::from_code(code);
            let tone = match trust {
                Trust::Signed(_) | Trust::Unknown => Tone::Off,
                _ => Tone::Todo,
            };
            (trust.text(), tone)
        }
    }
}

/// How it starts, and for a task how often and with which rights.
pub(super) fn how(code: &str) -> Option<String> {
    let (name, start) = Start::of_code(code);
    let from = [Source::Run, Source::Once, Source::Folder, Source::Logon, Source::Service, Source::Task, Source::Timed].into_iter().find(|s| format!("{s:?}") == name).map(source)?;
    let more = start.text();
    Some(if more.is_empty() { from.into() } else { format!("{from}  ·  {more}") })
}

/// The task of a notice, when it can be switched off here. The bar sees tasks that this window may not, and the elevated helper
/// asks everything again.
fn task_of(n: &Notice) -> Option<&str> {
    let task = matches!(n.kind, Kind::Autorun | Kind::Mismatch) && matches!(Start::of_code(&n.how).0, "Task" | "Timed");
    (task && task_off::of_pc(&n.name, &n.file, &n.command).is_none() && task_off::may(&n.name, &n.file, &Trust::from_code(&n.by), n.by == "tool", n.by == "winy", &winy_common::launch::windows_dir())).then_some(n.name.as_str())
}

/// The end of a task's name is what a person knows it by.
fn short(n: &Notice) -> String {
    if n.kind == Kind::Exclusion {
        return tail(&exclusions::of_notice(n), 60);
    }
    let last = |s: &str| s.rsplit('\\').next().unwrap_or(s).to_string();
    let (name, file) = (last(&n.name), last(&n.file));
    tail(&if file.is_empty() || name.to_lowercase().starts_with(&file.to_lowercase()) { name } else { format!("{name} ({file})") }, 48)
}

fn day_name(date: &str, today: &str, yesterday: &str) -> String {
    let near = if date == today {
        t!("Сегодня", "Today", ja: "今日", pt: "Hoje", zh: "今天", es: "Hoy", de: "Heute", fr: "Aujourd’hui", tr: "Bugün", tw: "今天", ko: "오늘", uk: "Сьогодні", id: "Hari ini")
    } else if date == yesterday {
        t!("Вчера", "Yesterday", ja: "昨日", pt: "Ontem", zh: "昨天", es: "Ayer", de: "Gestern", fr: "Hier", tr: "Dün", tw: "昨天", ko: "어제", uk: "Учора", id: "Kemarin")
    } else {
        return date.into();
    };
    format!("{near}, {date}")
}

pub(super) fn made_by() -> &'static str {
    t!("Кто сделал", "Made by", ja: "作成者", pt: "Feito por", zh: "制作者", es: "Creado por", de: "Hersteller", fr: "Créé par", tr: "Yapan", tw: "製作者", ko: "만든 곳", uk: "Хто зробив", id: "Dibuat oleh")
}

pub(super) fn file_label() -> &'static str {
    t!("Файл", "File", ja: "ファイル", pt: "Arquivo", zh: "文件", es: "Archivo", de: "Datei", fr: "Fichier", tr: "Dosya", tw: "檔案", ko: "파일", uk: "Файл", id: "Berkas")
}

pub(super) fn address_label() -> &'static str {
    t!("Адрес", "Address", ja: "接続先", pt: "Endereço", zh: "地址", es: "Dirección", de: "Adresse", fr: "Adresse", tr: "Adres", tw: "位址", ko: "주소", uk: "Адреса", id: "Alamat")
}

pub(super) fn command_label() -> &'static str {
    t!("Команда", "Command", ja: "コマンド", pt: "Comando", zh: "命令", es: "Comando", de: "Befehl", fr: "Commande", tr: "Komut", tw: "命令", ko: "명령", uk: "Команда", id: "Perintah")
}

/// The program of Windows it is named after. A valid signature settles it: the name then belongs to the maker who signed.
pub(super) fn imitated(n: &Notice) -> Option<&'static str> {
    notices::lookalike(&n.file).filter(|_| n.by != "winy" && !n.by.starts_with('+'))
}

pub(super) fn imitates(real: &str) -> String {
    tf!("Похоже на {real} из Windows, но это не она", "Looks like {real} of Windows, but is not", ja: "Windows の {real} に似ていますが別物です", pt: "Parece o {real} do Windows, mas não é", zh: "像 Windows 的 {real}，但不是", es: "Parece {real} de Windows, pero no lo es", de: "Ähnelt {real} von Windows, ist es aber nicht", fr: "Ressemble à {real} de Windows, mais ne l’est pas", tr: "Windows’un {real} dosyasına benziyor, ama değil", tw: "像 Windows 的 {real}，但不是", ko: "Windows의 {real}과 비슷하지만 다릅니다", uk: "Схоже на {real} з Windows, але це не вона", id: "Mirip {real} milik Windows, tetapi bukan")
}

fn details(out: &mut Vec<Row>, n: &Notice) {
    out.push(Row::Info(what(n.kind).into(), how(&n.how).unwrap_or_default()));
    match n.kind {
        Kind::Upload => return,
        Kind::Exclusion => {
            out.extend(exclusions::details(n));
            out.push(Row::Item(ask::copy_label().into(), String::new(), Cmd::NoticeAsk(Some(n.at))));
            return;
        }
        _ => {}
    }
    out.extend(back::is_back(n));
    let (who, tone) = by(&n.by);
    out.push(Row::State(made_by().into(), who, tone));
    if n.kind == Kind::Mismatch {
        out.extend(mismatch::why().map(|s| Row::Info(s.into(), String::new())));
    }
    if let Some(real) = imitated(n) {
        out.push(Row::State(imitates(real), t!("Стоит проверить", "Worth a check", ja: "要確認", pt: "Vale verificar", zh: "值得检查", es: "Conviene comprobar", de: "Prüfen", fr: "À vérifier", tr: "Kontrol edin", tw: "值得檢查", ko: "확인 필요", uk: "Варто перевірити", id: "Perlu diperiksa").into(), Tone::Todo));
    }
    if !n.file.is_empty() {
        out.push(Row::Info(file_label().into(), tail(&n.file, 66)));
    }
    if n.kind == Kind::Usage {
        out.push(Row::Info(address_label().into(), n.command.clone()));
        out.push(Row::Item(format!("{}…", super::contacts::title()), String::new(), Cmd::ContactsOpen));
    } else if !n.command.is_empty() && !n.command.trim_matches('"').eq_ignore_ascii_case(&n.file) {
        out.extend(command::rows(&n.command, &n.file));
    }
    if !n.file.is_empty() {
        out.push(Row::Item(t!("Показать файл в папке…", "Show the file in its folder…", ja: "フォルダーでファイルを表示…", pt: "Mostrar o arquivo na pasta…", zh: "在文件夹中显示文件…", es: "Mostrar el archivo en su carpeta…", de: "Datei im Ordner anzeigen…", fr: "Afficher le fichier dans son dossier…", tr: "Dosyayı klasöründe göster…", tw: "在資料夾中顯示檔案…", ko: "폴더에서 파일 표시…", uk: "Показати файл у папці…", id: "Tampilkan berkas di foldernya…").into(), String::new(), Cmd::NoticeFile(n.file.clone())));
    }
    let away = back::rows_of(n);
    if !away.is_empty() {
        out.extend(away);
    } else if let Some(task) = task_of(n) {
        out.extend(task_off::rows_of_one(task));
    } else if matches!(n.kind, Kind::Autorun | Kind::Mismatch) && Start::of_code(&n.how).0 != "Timed" {
        // its Startup page has no tasks at a time
        out.push(Row::Item(t!("Отключить в диспетчере задач…", "Switch it off in Task Manager…", ja: "タスク マネージャーで無効にする…", pt: "Desativar no Gerenciador de Tarefas…", zh: "在任务管理器中禁用…", es: "Desactivarlo en el Administrador de tareas…", de: "Im Task-Manager deaktivieren…", fr: "Désactiver dans le Gestionnaire des tâches…", tr: "Görev Yöneticisi’nde devre dışı bırak…", tw: "在工作管理員中停用…", ko: "작업 관리자에서 끄기…", uk: "Вимкнути в диспетчері завдань…", id: "Matikan di Manajer Tugas…").into(), String::new(), Cmd::AutorunManage));
    }
    out.push(Row::Item(ask::copy_label().into(), String::new(), Cmd::NoticeAsk(Some(n.at))));
}

/// The details belong to the line above them.
pub(super) fn indent(row: &mut Row) {
    if let Row::Info(s, _) | Row::Item(s, _, _) | Row::State(s, _, _) = row {
        s.insert_str(0, "\u{2003}\u{2003}");
    }
}

/// `at` of the new ones that open by themselves.
fn first_open(unread: &[Notice]) -> impl Iterator<Item = u64> + '_ {
    unread.iter().take(OPEN_FIRST).map(|n| n.at)
}

pub(super) fn rows() -> Vec<Row> {
    let (all, unread) = (notices::all(), notices::unread());
    let mut guard = OPEN.lock().unwrap();
    let open = guard.get_or_insert_default();
    if !unread.is_empty() {
        open.extend(first_open(&unread));
        notices::mark_read(); // the mark on the bar goes
    }
    let mut out = vec![];
    if all.is_empty() {
        out.push(Row::Info(t!("Пока ничего. Новое появится здесь и останется, даже если уведомление уже исчезло", "Nothing yet. What comes up is kept here, also after the notice is gone", ja: "まだ何もありません。通知が消えた後もここに残ります", pt: "Nada ainda. O que surgir fica aqui, mesmo depois que o aviso some", zh: "暂无内容。新的情况会保留在这里，即使通知已消失", es: "Nada todavía. Lo que aparezca queda aquí, aunque el aviso ya no esté", de: "Noch nichts. Neues bleibt hier stehen, auch wenn der Hinweis schon weg ist", fr: "Rien pour l’instant. Ce qui survient reste ici, même après la disparition de l’avis", tr: "Henüz bir şey yok. Yeni olanlar, bildirim kaybolsa da burada kalır", tw: "目前沒有內容。新的情況會保留在這裡，即使通知已消失", ko: "아직 없습니다. 알림이 사라진 뒤에도 여기에 남습니다", uk: "Поки нічого. Нове з’явиться тут і залишиться, навіть якщо сповіщення вже зникло", id: "Belum ada. Yang muncul disimpan di sini, juga setelah pemberitahuannya hilang").into(), String::new()));
    }
    if !all.is_empty() {
        out.push(Row::Item(ask::copy_all_label().into(), String::new(), Cmd::NoticeAsk(None)));
        out.push(Row::Item(ask::save_label().into(), String::new(), Cmd::NoticeSave));
    }
    let (today, yesterday) = notices::days();
    let mut day = "";
    for n in &all {
        let (date, time) = n.when.split_once(' ').unwrap_or((&n.when, ""));
        if date != day {
            out.push(Row::Header(day_name(date, &today, &yesterday)));
            day = date;
        }
        let shown = open.contains(&n.at);
        let who = if matches!(n.kind, Kind::Upload | Kind::Exclusion) { String::new() } else { format!("  ·  {}", by(&n.by).0) };
        out.push(Row::Item(short(n), format!("{time}{who}"), Cmd::Notice(n.at, shown)));
        if shown {
            let from = out.len();
            details(&mut out, n);
            out[from..].iter_mut().for_each(indent);
        }
    }
    if !all.is_empty() {
        out.push(Row::Header(String::new()));
        out.push(Row::Item(t!("Очистить список", "Clear the list", ja: "一覧を消去", pt: "Limpar a lista", zh: "清空列表", es: "Vaciar la lista", de: "Liste leeren", fr: "Vider la liste", tr: "Listeyi temizle", tw: "清除清單", ko: "목록 지우기", uk: "Очистити список", id: "Kosongkan daftar").into(), String::new(), Cmd::NoticesClear));
    }
    out.push(Row::Info(t!("Список хранится только на этом компьютере. Подпись показывает, кто сделал файл, а не то, что он безвреден", "The list stays on this PC. A signature says who made a file, not that it is harmless", ja: "一覧はこの PC にのみ保存されます。署名は作成者を示すもので、安全の証明ではありません", pt: "A lista fica só neste PC. A assinatura diz quem fez o arquivo, não que ele é inofensivo", zh: "列表仅保存在此电脑上。签名只说明文件由谁制作，并不表示无害", es: "La lista queda solo en este PC. La firma dice quién hizo el archivo, no que sea inofensivo", de: "Die Liste bleibt auf diesem PC. Eine Signatur sagt, wer eine Datei gemacht hat, nicht dass sie harmlos ist", fr: "La liste reste sur ce PC. Une signature dit qui a créé un fichier, pas qu’il est inoffensif", tr: "Liste yalnızca bu bilgisayarda kalır. İmza dosyayı kimin yaptığını söyler, zararsız olduğunu değil", tw: "清單僅保存在此電腦上。簽章只說明檔案由誰製作，並不表示無害", ko: "목록은 이 PC에만 보관됩니다. 서명은 만든 곳을 알려 줄 뿐 무해하다는 뜻은 아닙니다", uk: "Список зберігається лише на цьому комп’ютері. Підпис показує, хто зробив файл, а не те, що він нешкідливий", id: "Daftar ini tetap di PC ini. Tanda tangan menunjukkan siapa pembuatnya, bukan bahwa berkasnya aman").into(), String::new()));
    out
}

pub(crate) fn notice(at: u64) {
    let mut guard = OPEN.lock().unwrap();
    let open = guard.get_or_insert_default();
    if !open.remove(&at) {
        open.insert(at);
    }
}

pub(crate) fn notices_clear() {
    notices::clear();
}

pub(crate) fn notice_file(path: &str) {
    let path = path.replace('"', "");
    if !std::path::Path::new(&path).is_file() {
        return note(Trust::Missing.text());
    }
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{path}\"")).spawn();
}

/// The card's picture: a bell.
pub(super) unsafe fn bell(g: *mut windows_sys::Win32::Graphics::GdiPlus::GpGraphics, pen: *mut windows_sys::Win32::Graphics::GdiPlus::GpPen, ax: &dyn Fn(f32) -> f32, ay: &dyn Fn(f32) -> f32, k: f32) {
    unsafe {
        super::icons::stroke_arc(g, pen, ax(12.0), ay(10.4), 5.4 * k, 180.0, 180.0, false);
        super::icons::stroke_poly(g, pen, &[(ax(6.6), ay(10.4)), (ax(6.6), ay(14.6)), (ax(4.6), ay(17.4)), (ax(19.4), ay(17.4)), (ax(17.4), ay(14.6)), (ax(17.4), ay(10.4))], false);
        super::icons::stroke_arc(g, pen, ax(12.0), ay(18.0), 2.2 * k, 20.0, 140.0, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn details_say_who_made_it_and_warn_of_an_imitated_name() {
        let rows = |by: &str| {
            let mut out = vec![];
            let n = Notice { by: by.into(), how: "Service".into(), command: r"C:\x\nvchost.exe -k".into(), ..Notice::new(Kind::Autorun, "NvHost", r"C:\x\nvchost.exe") };
            details(&mut out, &n);
            out
        };
        let states = |v: &[Row]| v.iter().filter(|r| matches!(r, Row::State(..))).count();
        assert_eq!(states(&rows("unsigned")), 2);
        assert_eq!(states(&rows("+NVIDIA Corporation")), 1, "signed: the name is the maker's own");
        assert!(rows("unsigned").iter().any(|r| matches!(r, Row::Item(_, _, Cmd::NoticeFile(f)) if f == r"C:\x\nvchost.exe")));
        assert!(rows("unsigned").iter().any(|r| matches!(r, Row::Item(_, _, Cmd::AutorunManage))));
        assert!(rows("unsigned").iter().any(|r| matches!(r, Row::Item(_, _, Cmd::NoticeAsk(Some(0))))));
    }

    #[test]
    fn a_task_is_switched_off_here_and_the_rest_in_task_manager() {
        let rows = |kind, how: &str, by: &str, name: &str| {
            let mut out = vec![];
            details(&mut out, &Notice { by: by.into(), how: how.into(), command: r"C:\Users\u\up.exe".into(), ..Notice::new(kind, name, r"C:\Users\u\up.exe") });
            let has = |f: &dyn Fn(&Cmd) -> bool| out.iter().any(|r| matches!(r, Row::Item(_, _, c) if f(c)));
            (has(&|c| matches!(c, Cmd::AutorunSwitch(n, false) if n == name)), has(&|c| matches!(c, Cmd::AutorunManage)))
        };
        // the miner of the report: a task every three minutes with a copied signature
        assert_eq!(rows(Kind::Mismatch, "Timed 3 admin", "mismatch", r"\winy test\Up"), (true, false));
        assert_eq!(rows(Kind::Mismatch, "Timed 3 admin", "mismatch", r"\Microsoft\Windows\winy test"), (true, false));
        assert_eq!(rows(Kind::Autorun, "Timed", "unsigned", r"\winy test\Up"), (true, false));
        assert_eq!(rows(Kind::Autorun, "Task admin", "+Vendor Inc", r"\winy test\Up"), (true, false));
        for by in ["winy", "+Microsoft Windows"] {
            assert_eq!(rows(Kind::Autorun, "Timed", by, r"\winy test\Up"), (false, false), "{by}: Task Manager does not list it");
        }
        assert_eq!(rows(Kind::Mismatch, "Run", "mismatch", "Up"), (false, true));
        assert_eq!(rows(Kind::Autorun, "Service", "unsigned", "Up"), (false, true));
    }

    #[test]
    fn only_what_is_odd_and_new_calls_from_the_overview() {
        let n = |kind, by: &str, when: &str| Notice { by: by.into(), when: when.into(), ..Notice::new(kind, "Up", r"C:\x\up.exe") };
        let list = [
            n(Kind::Autorun, "+Vendor Inc", "2026-12-30 08:00"),
            n(Kind::Autorun, "winy", "2026-12-30 08:00"),
            n(Kind::Usage, "+Vendor Inc", "2026-12-30 08:00"),
            n(Kind::Autorun, "unsigned", "2026-12-30 08:00"),
            n(Kind::Autorun, "tool", "2026-12-25 00:01"),
            n(Kind::Mismatch, "mismatch", "2026-12-26 08:00"),
            n(Kind::Exclusion, "", "2026-12-26 08:00"),
            n(Kind::Mismatch, "mismatch", "2026-12-24 23:59"),
            Notice { how: format!("Timed{}", winy_common::autoruns::gone::BACK), ..n(Kind::Autorun, "+Vendor Inc", "2026-12-26 08:00") },
        ];
        assert_eq!(to_look(&list, "2026-12-25"), 5);
    }

    #[test]
    fn days_nearby_have_names() {
        let name = |d| day_name(d, "2026-03-01", "2026-02-28");
        assert!(name("2026-03-01").ends_with(", 2026-03-01") && name("2026-02-28").ends_with(", 2026-02-28"));
        assert_eq!(name("2026-02-27"), "2026-02-27");
    }

    #[test]
    fn every_way_to_start_has_a_name() {
        assert!(how("Service").is_some() && how("Timed").is_some() && how("Run").is_some());
        assert_eq!((how(""), how("x")), (None, None));
        let h = how("Timed 3 admin").unwrap();
        assert!(h.starts_with(&how("Timed").unwrap()) && h.ends_with(&Start::of_code("Timed 3 admin").1.text()) && h.contains('3'), "{h}");
    }
}
