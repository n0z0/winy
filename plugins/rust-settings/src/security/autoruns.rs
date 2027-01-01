//! "What starts by itself": every program, service and task that starts without the user, who signed it, and what is worth a look.
use super::*;
use std::{collections::HashMap, sync::atomic::Ordering::SeqCst, time::{Duration, Instant, SystemTime}};
use winy_common::{autoruns::{self, Entry, Source, admin::{self, Mark}}, bait, inside::inside, signature::{Trust, check}};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Group {
    Mismatch,
    Look,
    Other,
    Winy,
    Microsoft,
}

struct Seen {
    entry: Entry,
    trust: Trust,
    group: Group,
    /// A tool such as cmd.exe that runs what its arguments say.
    tool: bool,
    /// A task that can be switched off here.
    off: bool,
    /// Only the bar can read it, and this is all that it says about the arguments.
    unseen: Option<Mark>,
}

/// When it was read, the entries, the tasks that were switched off here, and whether those only for an administrator are in it.
type List = (Instant, Vec<Seen>, Vec<String>, bool);
static LIST: Mutex<Option<List>> = Mutex::new(None);
/// Something was switched: the list is read again.
static STALE: AtomicBool = AtomicBool::new(false);
/// When the bar wrote its list that was read last: a task that it sees again is on the page soon.
static WRITTEN: Mutex<Option<SystemTime>> = Mutex::new(None);
static READING: AtomicBool = AtomicBool::new(false);
static ALL: AtomicBool = AtomicBool::new(false);
const FRESH: Duration = Duration::from_secs(60);

/// A signature only says who made a file: without one, or with a tool that runs other things, a person has to look.
pub(super) fn group(trust: &Trust, tool: bool, winy: bool) -> Group {
    match trust {
        Trust::Mismatch => Group::Mismatch,
        Trust::Missing | Trust::Invalid => Group::Look,
        _ if tool => Group::Look,
        _ if winy => Group::Winy,
        Trust::Unsigned => Group::Look,
        // that certificate is for the drivers of other makers
        Trust::Signed(n) if n.starts_with("Microsoft ") && !n.contains("Hardware Compatibility") => Group::Microsoft,
        Trust::Signed(_) | Trust::Unknown => Group::Other,
    }
}

/// The folders of Winy's programs, below Program Files where only an administrator can write.
fn winy_folders() -> Vec<String> {
    let known = winy_common::install::installed_components().into_iter().flat_map(|(id, _)| winy_common::install::component_exe_paths(id)).chain([crate::rows::winy_exe()]);
    known.filter_map(|p| Some(p.parent()?.display().to_string())).collect()
}

fn windir() -> String {
    winy_common::launch::windows_dir()
}

/// Signatures that were checked: by file, its time and its size.
type Checked = HashMap<(String, Option<SystemTime>, u64), Trust>;

/// The bar's list has no arguments, only what they mean. Every program of the account can write it, so a mark that is missing calms
/// nobody about cmd.exe; and a program that is not of Windows is judged by its own signature, whatever stands behind it.
fn is_tool_unseen(mark: Mark, command: &str, file: &str, windir: &str) -> bool {
    autoruns::names_a_tool(command, file, windir) || mark == Mark::Tool || mark == Mark::Disguised && inside(file, windir)
}

fn judge(entry: Entry, unseen: Option<Mark>, ours: &[String], windir: &str, checked: &mut Checked) -> Seen {
    let mut ask = |file: &str| {
        if file.is_empty() || file.contains('%') {
            return Trust::Unknown;
        }
        let meta = std::fs::metadata(file).ok();
        let key = (file.to_lowercase(), meta.as_ref().and_then(|m| m.modified().ok()), meta.map_or(0, |m| m.len()));
        checked.entry(key).or_insert_with(|| check(file)).clone()
    };
    let mut trust = ask(&entry.file);
    if unseen.is_some() && trust == Trust::Missing && entry.command.contains('%') {
        trust = Trust::Unknown; // the task of another account: the bar put its own folders there
    }
    let tool = match unseen {
        None => autoruns::is_tool(&entry.command, &entry.file, windir),
        Some(mark) => is_tool_unseen(mark, &entry.command, &entry.file, windir),
    };
    let own = |file: &str| ours.iter().any(|d| inside(file, d));
    let (task, winy) = (matches!(entry.source, Source::Task | Source::Timed), own(&entry.file));
    let off = task
        && match task_off::of_pc(&entry.name, &entry.file, &entry.command) {
            Some(file) => task_off::may(&entry.name, &file, &ask(&file), tool, own(&file), windir),
            None => task_off::may(&entry.name, &entry.file, &trust, tool, winy, windir),
        };
    Seen { group: group(&trust, tool, winy), entry, trust, tool, off, unseen }
}

/// For the elevated helper: whether the task runs something that is neither Windows' nor Winy's.
pub(super) fn may_switch(path: &str) -> bool {
    let (ours, windir, mut checked) = (winy_folders(), windir(), Checked::new());
    autoruns::task(path).into_iter().any(|e| judge(e, None, &ours, &windir, &mut checked).off)
}

/// The task was switched: its row goes at once, the rest follows.
pub(super) fn changed(path: &str) {
    task_off::forget(path);
    if let Some((_, list, ..)) = LIST.lock().unwrap().as_mut() {
        list.retain(|s| !(s.off && s.entry.name == path));
    }
    STALE.store(true, SeqCst);
}

fn read() {
    if READING.swap(true, SeqCst) {
        return;
    }
    STALE.store(false, SeqCst);
    *WRITTEN.lock().unwrap() = admin::written();
    std::thread::spawn(|| {
        static CHECKED: Mutex<Option<Checked>> = Mutex::new(None);
        let (ours, windir) = (winy_folders(), windir());
        let (tasks, off) = (autoruns::tasks(), task_off::list());
        // this window sees them all with those rights, and nothing can be said when the Task Scheduler does not answer
        let unseen = tasks.as_ref().filter(|_| !winy_common::proc::elevated()).map_or(vec![], |own| admin::unseen(own, &off));
        let whole = tasks.is_some() && (winy_common::proc::elevated() || admin::listed() && !winy_common::proc::pids("topbar.exe").is_empty());
        let own = autoruns::plain().into_iter().chain(tasks.unwrap_or_default()).map(|e| (e, None));
        let mut checked = CHECKED.lock().unwrap().take().unwrap_or_default();
        let mut out: Vec<Seen> = own.chain(unseen.into_iter().map(|(e, m)| (e, Some(m)))).map(|(e, m)| judge(e, m, &ours, &windir, &mut checked)).collect();
        *CHECKED.lock().unwrap() = Some(checked);
        out.sort_by(|a, b| b.entry.last.cmp(&a.entry.last).then_with(|| a.entry.name.to_lowercase().cmp(&b.entry.name.to_lowercase())));
        *LIST.lock().unwrap() = Some((Instant::now(), out, off, whole));
        READING.store(false, SeqCst);
        ping();
    });
}

pub(super) fn source(s: Source) -> &'static str {
    match s {
        Source::Run | Source::Folder => t!("При входе", "At sign-in", ja: "サインイン時", pt: "Ao entrar", zh: "登录时", es: "Al iniciar sesión", de: "Bei der Anmeldung", fr: "À l’ouverture de session", tr: "Oturum açılışında", tw: "登入時", ko: "로그인 시", uk: "Під час входу", id: "Saat masuk"),
        Source::Once => t!("Один раз при входе", "Once, at sign-in", ja: "次回サインイン時に 1 回", pt: "Uma vez, ao entrar", zh: "登录时运行一次", es: "Una vez, al iniciar sesión", de: "Einmal bei der Anmeldung", fr: "Une fois, à l’ouverture de session", tr: "Oturum açılışında bir kez", tw: "登入時執行一次", ko: "로그인 시 한 번", uk: "Один раз під час входу", id: "Sekali, saat masuk"),
        Source::Logon => t!("Вместе с Windows", "Together with Windows", ja: "Windows と同時", pt: "Junto com o Windows", zh: "随 Windows 启动", es: "Junto con Windows", de: "Zusammen mit Windows", fr: "Avec Windows", tr: "Windows ile birlikte", tw: "隨 Windows 啟動", ko: "Windows와 함께", uk: "Разом із Windows", id: "Bersama Windows"),
        Source::Service => t!("Служба", "Service", ja: "サービス", pt: "Serviço", zh: "服务", es: "Servicio", de: "Dienst", fr: "Service", tr: "Hizmet", tw: "服務", ko: "서비스", uk: "Служба", id: "Layanan"),
        Source::Task => t!("Задача при входе или запуске", "Task at sign-in or start-up", ja: "サインイン時または起動時のタスク", pt: "Tarefa ao entrar ou ligar", zh: "登录或启动时的任务", es: "Tarea al iniciar sesión o arrancar", de: "Aufgabe bei Anmeldung oder Start", fr: "Tâche à l’ouverture ou au démarrage", tr: "Oturum veya açılış görevi", tw: "登入或啟動時的工作", ko: "로그인 또는 시작 시 작업", uk: "Завдання під час входу або запуску", id: "Tugas saat masuk atau saat PC menyala"),
        Source::Timed => t!("Задача по расписанию", "Scheduled task", ja: "スケジュールされたタスク", pt: "Tarefa agendada", zh: "计划任务", es: "Tarea programada", de: "Geplante Aufgabe", fr: "Tâche planifiée", tr: "Zamanlanmış görev", tw: "排程工作", ko: "예약된 작업", uk: "Завдання за розкладом", id: "Tugas terjadwal"),
    }
}

fn who(s: &Seen) -> String {
    match &s.trust {
        Trust::Missing | Trust::Invalid | Trust::Mismatch => s.trust.text(),
        _ if s.tool => runs_command(),
        _ if s.group == Group::Winy => "Winy".into(),
        t => t.text(),
    }
}

pub(super) fn runs_command() -> String {
    t!("Выполняет команду", "Runs a command", ja: "コマンドを実行", pt: "Executa um comando", zh: "运行命令", es: "Ejecuta un comando", de: "Führt einen Befehl aus", fr: "Exécute une commande", tr: "Komut çalıştırır", tw: "執行命令", ko: "명령 실행", uk: "Виконує команду", id: "Menjalankan perintah").into()
}

/// The end of a long text: that is where the file's name and its arguments are.
pub(super) fn tail(s: &str, n: usize) -> String {
    let skip = s.chars().count().saturating_sub(n);
    let end: String = s.chars().skip(skip).collect();
    if skip > 0 { format!("…{end}") } else { end }
}

fn push(out: &mut Vec<Row>, list: &[Seen], group: Group) {
    for s in list.iter().filter(|s| s.group == group) {
        let e = &s.entry;
        let from = if e.last.is_empty() { source(e.source).to_string() } else { format!("{}  ·  {}", source(e.source), e.last) };
        let name = tail(&e.name, 48);
        out.push(if s.off { Row::Item(name, format!("{}  ·  {}", who(s), task_off::label()), Cmd::AutorunSwitch(e.name.clone(), false)) } else { Row::Info(name, who(s)) });
        let code = bait::encoded(&e.command);
        out.push(Row::Info(from, match &code {
            Some(c) => command::beginning(&c.line, &e.file),
            None => tail(if s.tool && s.unseen.is_none() || e.file.is_empty() { &e.command } else { &e.file }, 60),
        }));
        out.extend(code.iter().flat_map(|c| command::disguised(c, 2)));
        if s.unseen == Some(Mark::Disguised) {
            out.extend(bait::disguised().map(|s| Row::Info(s.into(), String::new())));
        }
        let start = if matches!(group, Group::Mismatch | Group::Look) { e.start.text() } else { String::new() };
        let more = [s.unseen.map_or("", only_admin), &start].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  ");
        if !more.is_empty() {
            out.push(Row::Info(more, String::new()));
        }
    }
}

/// At the end of the line of a folded group.
pub(super) fn fold_label(open: bool) -> &'static str {
    if open { t!("Скрыть", "Hide", ja: "隠す", pt: "Ocultar", zh: "隐藏", es: "Ocultar", de: "Ausblenden", fr: "Masquer", tr: "Gizle", tw: "隱藏", ko: "숨기기", uk: "Сховати", id: "Sembunyikan") } else { t!("Показать", "Show", ja: "表示", pt: "Mostrar", zh: "显示", es: "Mostrar", de: "Anzeigen", fr: "Afficher", tr: "Göster", tw: "顯示", ko: "표시", uk: "Показати", id: "Tampilkan") }
}

fn only_admin(mark: Mark) -> &'static str {
    match mark {
        Mark::None => t!("Видно только администратору", "Only an administrator can see this", ja: "管理者だけに表示されます", pt: "Só um administrador pode ver isto", zh: "只有管理员能看到", es: "Solo un administrador puede ver esto", de: "Nur ein Administrator kann das sehen", fr: "Seul un administrateur peut voir ceci", tr: "Bunu yalnızca bir yönetici görebilir", tw: "只有系統管理員能看到", ko: "관리자만 볼 수 있습니다", uk: "Бачить лише адміністратор", id: "Hanya administrator yang bisa melihat ini"),
        _ => t!("Её и всю её команду видно только администратору", "Only an administrator can see this and its full command", ja: "管理者だけに、コマンド全体とともに表示されます", pt: "Só um administrador pode ver isto e o comando completo", zh: "只有管理员能看到它及其完整命令", es: "Solo un administrador puede ver esto y su comando completo", de: "Nur ein Administrator kann das und den ganzen Befehl sehen", fr: "Seul un administrateur peut voir ceci et sa commande complète", tr: "Bunu ve tam komutunu yalnızca bir yönetici görebilir", tw: "只有系統管理員能看到它及其完整命令", ko: "관리자만 이것과 전체 명령을 볼 수 있습니다", uk: "Її та всю її команду бачить лише адміністратор", id: "Hanya administrator yang bisa melihat ini dan perintah lengkapnya"),
    }
}

fn warn() -> Option<bool> {
    Some(autoruns::warn_on())
}

pub(crate) fn autorun_warn() {
    if !autoruns::set_warn(!autoruns::warn_on()) {
        note(super::defender::blocked_text());
    }
}

/// Shows or hides the long list of Windows' own.
pub(crate) fn autorun_all() {
    ALL.fetch_xor(true, SeqCst);
}

/// Task Manager's Startup page, where they can be switched off (Winy's own when it replaces Windows').
pub(crate) unsafe fn autorun_manage(hwnd: HWND) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    unsafe { ShellExecuteW(hwnd, wide("open").as_ptr(), wide("taskmgr.exe").as_ptr(), wide("/0 /startup").as_ptr(), null(), SW_SHOWNORMAL) };
}

pub(super) fn summary() -> String {
    t!("Программы, службы и задачи, которые запускаются без вас.", "Programs, services and tasks that start without you.", ja: "自動的に起動するプログラム、サービス、タスク。", pt: "Programas, serviços e tarefas que iniciam sem você.", zh: "无需您操作即可启动的程序、服务和任务。", es: "Programas, servicios y tareas que se inician sin ti.", de: "Programme, Dienste und Aufgaben, die ohne Sie starten.", fr: "Programmes, services et tâches qui démarrent sans vous.", tr: "Siz olmadan başlayan programlar, hizmetler ve görevler.", tw: "不需您操作就會啟動的程式、服務與工作。", ko: "사용자 없이 시작되는 프로그램, 서비스 및 작업.", uk: "Програми, служби й завдання, що запускаються без вас.", id: "Program, layanan, dan tugas yang berjalan tanpa Anda buka.").into()
}

pub(super) fn rows() -> Vec<Row> {
    let mut out = vec![Row::Switch(t!("Сообщать, когда что-то новое начинает запускаться само", "Tell me when something new starts by itself", ja: "新しいものが自動で起動するようになったら通知", pt: "Avisar quando algo novo passar a iniciar sozinho", zh: "有新项目自行启动时通知我", es: "Avisar cuando algo nuevo empiece a iniciarse solo", de: "Melden, wenn etwas Neues von selbst startet", fr: "Me prévenir quand un nouvel élément démarre tout seul", tr: "Yeni bir şey kendiliğinden başladığında bildir", tw: "有新項目自行啟動時通知我", ko: "새 항목이 스스로 시작되면 알림", uk: "Повідомляти, коли щось нове починає запускатися саме", id: "Beri tahu saya kalau ada yang baru mulai berjalan sendiri").into(), warn, Op::AutorunWarn)];
    if !crate::rows::topbar_installed() {
        out.push(uploads::needs_bar());
    }
    out.push(Row::Item(t!("Отключить что-нибудь в диспетчере задач…", "Switch something off in Task Manager…", ja: "タスク マネージャーで無効にする…", pt: "Desativar algo no Gerenciador de Tarefas…", zh: "在任务管理器中关闭…", es: "Desactivar algo en el Administrador de tareas…", de: "Im Task-Manager ausschalten…", fr: "Désactiver dans le Gestionnaire des tâches…", tr: "Görev Yöneticisi’nde kapat…", tw: "在工作管理員中關閉…", ko: "작업 관리자에서 끄기…", uk: "Вимкнути щось у диспетчері завдань…", id: "Matikan salah satunya di Manajer Tugas…").into(), String::new(), Cmd::AutorunManage));
    let guard = LIST.lock().unwrap();
    if STALE.load(SeqCst) || admin::written() != *WRITTEN.lock().unwrap() || guard.as_ref().is_none_or(|l| l.0.elapsed() > FRESH) {
        read();
    }
    let Some((_, list, off, whole)) = guard.as_ref() else {
        out.push(Row::Info(t!("Читаю список и проверяю подписи, это займёт несколько секунд…", "Reading the list and checking signatures, this takes some seconds…", ja: "一覧と署名を確認しています。数秒かかります…", pt: "Lendo a lista e verificando assinaturas, leva alguns segundos…", zh: "正在读取列表并检查签名，需要几秒钟…", es: "Leyendo la lista y comprobando firmas, tarda unos segundos…", de: "Liste und Signaturen werden geprüft, das dauert einige Sekunden…", fr: "Lecture de la liste et vérification des signatures, quelques secondes…", tr: "Liste okunuyor ve imzalar denetleniyor, birkaç saniye sürer…", tw: "正在讀取清單並檢查簽章，需要幾秒鐘…", ko: "목록을 읽고 서명을 확인하는 중입니다. 몇 초 걸립니다…", uk: "Читаю список і перевіряю підписи, це займе кілька секунд…", id: "Membaca daftar dan memeriksa tanda tangan, butuh beberapa detik…").into(), String::new()));
        return out;
    };
    let count = |g: Group| list.iter().filter(|s| s.group == g).count();
    if count(Group::Mismatch) > 0 {
        out.push(Row::Header(format!("{} ({})", Trust::Mismatch.text(), count(Group::Mismatch))));
        out.extend(autoruns::mismatch::why().map(|s| Row::Info(s.into(), String::new())));
        push(&mut out, list, Group::Mismatch);
    }
    out.push(Row::Header(format!("{} ({})", t!("Стоит посмотреть", "Worth a look", ja: "確認をおすすめ", pt: "Vale a pena olhar", zh: "值得查看", es: "Conviene revisar", de: "Einen Blick wert", fr: "À vérifier", tr: "Bakmaya değer", tw: "值得查看", ko: "살펴볼 항목", uk: "Варто глянути", id: "Perlu dilihat"), count(Group::Look))));
    out.push(Row::Info(t!("Это не значит, что программа вредна: не видно, кто её сделал или что она выполняет", "This does not mean harm: it is only not clear who made it or what it runs", ja: "有害という意味ではありません。作成者や実行内容が確認できないだけです", pt: "Não significa perigo: só não está claro quem fez ou o que executa", zh: "这不代表有害，只是无法确认作者或运行内容", es: "No significa peligro: solo no está claro quién lo hizo o qué ejecuta", de: "Das heißt nicht schädlich: nur unklar, von wem es ist oder was es ausführt", fr: "Cela ne veut pas dire nuisible : l’auteur ou l’action n’est pas clair", tr: "Zararlı demek değildir: yalnızca kimin yaptığı veya ne çalıştırdığı belli değil", tw: "這不代表有害，只是無法確認作者或執行內容", ko: "해롭다는 뜻이 아니라 만든 이나 실행 내용이 분명하지 않다는 뜻입니다", uk: "Це не означає шкоди: лише неясно, хто це створив або що воно виконує", id: "Ini bukan berarti berbahaya: hanya belum jelas siapa pembuatnya atau apa yang dijalankannya").into(), String::new()));
    push(&mut out, list, Group::Look);
    out.push(Row::Header(format!("{} ({})", t!("Другие программы", "Other programs", ja: "その他のプログラム", pt: "Outros programas", zh: "其他程序", es: "Otros programas", de: "Andere Programme", fr: "Autres programmes", tr: "Diğer programlar", tw: "其他程式", ko: "기타 프로그램", uk: "Інші програми", id: "Program lain"), count(Group::Other))));
    push(&mut out, list, Group::Other);
    out.push(Row::Header(format!("Winy ({})", count(Group::Winy))));
    push(&mut out, list, Group::Winy);
    out.extend(task_off::rows(off));
    out.push(Row::Header("Windows / Microsoft".into()));
    let all = ALL.load(SeqCst);
    out.push(Row::Item(format!("Windows / Microsoft ({})", count(Group::Microsoft)), fold_label(all).into(), Cmd::AutorunAll));
    if all {
        push(&mut out, list, Group::Microsoft);
    }
    out.extend(back::rows(list.iter().map(|s| &s.entry)));
    out.extend([
        Row::Header(sensors::not_shown().into()),
        Row::Info(if *whole { t!("Драйверы и расширения браузера", "Drivers and browser add-ons", ja: "ドライバーとブラウザーの拡張機能", pt: "Drivers e complementos do navegador", zh: "驱动程序和浏览器扩展", es: "Controladores y complementos del navegador", de: "Treiber und Browsererweiterungen", fr: "Pilotes et extensions de navigateur", tr: "Sürücüler ve tarayıcı eklentileri", tw: "驅動程式和瀏覽器擴充功能", ko: "드라이버와 브라우저 확장", uk: "Драйвери та розширення браузера", id: "Driver dan ekstensi peramban") } else { t!("Драйверы, расширения браузера и часть задач, видимых только администратору", "Drivers, browser add-ons, and some tasks that only an administrator can see", ja: "ドライバー、ブラウザー拡張機能、管理者だけに見える一部のタスク", pt: "Drivers, extensões do navegador e algumas tarefas que só um administrador vê", zh: "驱动程序、浏览器扩展，以及仅管理员可见的部分任务", es: "Controladores, extensiones del navegador y tareas que solo ve un administrador", de: "Treiber, Browser-Erweiterungen und Aufgaben, die nur ein Administrator sieht", fr: "Pilotes, extensions du navigateur et tâches visibles par un administrateur seulement", tr: "Sürücüler, tarayıcı eklentileri ve yalnızca yöneticinin görebildiği görevler", tw: "驅動程式、瀏覽器擴充功能，以及僅系統管理員可見的部分工作", ko: "드라이버, 브라우저 확장 및 관리자만 볼 수 있는 일부 작업", uk: "Драйвери, розширення браузера й частина завдань, видимих лише адміністратору", id: "Driver, add-on browser, dan beberapa tugas yang hanya terlihat oleh administrator") }.into(), String::new()),
        Row::Info(t!("Это не антивирус: хорошо спрятанный вирус может сюда не попасть", "This is no antivirus: a well hidden virus may not appear here", ja: "ウイルス対策ではありません。巧妙に隠れたウイルスは表示されないことがあります", pt: "Isto não é um antivírus: um vírus bem escondido pode não aparecer", zh: "这不是杀毒软件：隐藏很深的病毒可能不会显示", es: "Esto no es un antivirus: un virus bien oculto puede no aparecer", de: "Das ist kein Virenschutz: gut versteckte Viren können fehlen", fr: "Ce n’est pas un antivirus : un virus bien caché peut ne pas apparaître", tr: "Bu bir antivirüs değildir: iyi gizlenmiş bir virüs görünmeyebilir", tw: "這不是防毒軟體：隱藏很深的病毒可能不會顯示", ko: "백신이 아닙니다. 잘 숨은 바이러스는 나타나지 않을 수 있습니다", uk: "Це не антивірус: добре захований вірус може сюди не потрапити", id: "Ini bukan antivirus: virus yang bersembunyi dengan baik mungkin tidak muncul di sini").into(), String::new()),
    ]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_nobody_vouches_for_is_worth_a_look() {
        let by = |n: &str| Trust::Signed(n.into());
        assert_eq!(group(&by("Microsoft Windows"), false, false), Group::Microsoft);
        assert_eq!(group(&by("Microsoft Windows"), true, false), Group::Look, "cmd.exe is Microsoft's, its command is not");
        assert_eq!(group(&by("Microsoft Windows Hardware Compatibility Publisher"), false, false), Group::Other);
        assert_eq!(group(&by("Microsoftware Ltd"), false, false), Group::Other);
        assert_eq!(group(&Trust::Unsigned, false, false), Group::Look);
        assert_eq!(group(&Trust::Unsigned, false, true), Group::Winy);
        assert_eq!(group(&Trust::Missing, false, true), Group::Look);
        assert_eq!(group(&Trust::Invalid, false, false), Group::Look);
        for (tool, winy) in [(false, false), (true, false), (false, true)] {
            assert_eq!(group(&Trust::Mismatch, tool, winy), Group::Mismatch);
        }
        assert_eq!(group(&Trust::Unknown, false, false), Group::Other);
        let (win, up) = (r"C:\Windows", r"C:\Users\u\AppData\Roaming\up.exe");
        assert!(!is_tool_unseen(Mark::Disguised, r#""C:\Users\u\AppData\Roaming\up.exe""#, up, win), "its own signature counts");
        assert!(is_tool_unseen(Mark::Disguised, "\"conhost.exe\"", r"C:\Windows\System32\conhost.exe", win));
        assert!(is_tool_unseen(Mark::None, "\"cmd.exe\"", r"C:\Windows\System32\cmd.exe", win), "a mark that was taken away");
        assert!(is_tool_unseen(Mark::None, "\"%ComSpec%\"", r"C:\Windows\System32\cmd.exe", win), "behind a variable too");
        assert_eq!(tail("abcdef", 3), "…def");
        assert_eq!(tail("abc", 3), "abc");
    }
}
