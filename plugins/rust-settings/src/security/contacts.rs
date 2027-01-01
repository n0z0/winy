//! "What programs send": which address every program contacted and how much went there (`common::contacts`, written by the bar).
//! Windows' own programs stand here like all others: a valid signature says who made them, not what they do.
use super::{autoruns::tail, defender::blocked_text, notices::{by, indent}, *};
use std::collections::HashSet;
use winy_common::contacts::{self, Contact, Purpose, purpose};

/// Those that show their addresses.
static OPEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);
const PROGRAMS: usize = 60;
const ADDRESSES: usize = 40;

pub(super) fn title() -> String {
    t!("Куда обращаются программы", "What programs contact", ja: "プログラムの通信先", pt: "O que os programas contatam", zh: "程序连接了哪里", es: "Con qué se conectan los programas", de: "Womit sich Programme verbinden", fr: "Ce que contactent les programmes", tr: "Programların bağlandığı yerler", tw: "程式連線到哪裡", ko: "프로그램이 연결하는 곳", uk: "Куди звертаються програми", id: "Siapa yang dihubungi program").into()
}

pub(super) fn about() -> String {
    t!("Windows и все программы, подписанные или нет: куда они обращаются и сколько отправляют.", "Windows and every program, signed or not: where they connect and how much they send.", ja: "署名の有無を問わず、Windows とすべてのプログラムの接続先と送信量。", pt: "O Windows e todos os programas, assinados ou não: aonde se conectam e quanto enviam.", zh: "Windows 和所有程序，无论是否签名：连接到哪里、发送了多少。", es: "Windows y todos los programas, firmados o no: adónde se conectan y cuánto envían.", de: "Windows und alle Programme, signiert oder nicht: wohin sie sich verbinden und wie viel sie senden.", fr: "Windows et tous les programmes, signés ou non : où ils se connectent et combien ils envoient.", tr: "İmzalı olsun olmasın Windows ve tüm programlar: nereye bağlandıkları ve ne kadar gönderdikleri.", tw: "Windows 和所有程式，無論是否簽署：連線到哪裡、傳送了多少。", ko: "서명 여부와 관계없이 Windows와 모든 프로그램이 어디에 연결하고 얼마나 보내는지.", uk: "Windows і всі програми, підписані чи ні: куди вони звертаються і скільки надсилають.", id: "Windows dan semua program, bertanda tangan atau tidak: ke mana tersambung dan seberapa banyak yang dikirim.").into()
}

struct Program {
    name: String,
    file: String,
    by: String,
    sent: u64,
    times: u64,
    /// Usage data got out.
    tells: bool,
    to: Vec<Contact>,
}

fn rank(c: &Contact) -> (Purpose, bool, std::cmp::Reverse<u64>, std::cmp::Reverse<u64>) {
    (purpose(&c.to), !c.reached, std::cmp::Reverse(c.sent), std::cmp::Reverse(c.times))
}

/// Usage data first, then by how much was sent, then by how often it asked; inside a program the same.
fn programs(all: Vec<Contact>) -> Vec<Program> {
    let mut out: Vec<Program> = vec![];
    for c in all {
        let i = out.iter().position(|p| p.name == c.program).unwrap_or_else(|| {
            out.push(Program { name: c.program.clone(), file: c.file.clone(), by: c.by.clone(), sent: 0, times: 0, tells: false, to: vec![] });
            out.len() - 1
        });
        let p = &mut out[i];
        p.sent += c.sent;
        p.times += c.times.max(1); // one by number alone has none
        p.tells |= c.reached && purpose(&c.to) == Purpose::Usage;
        p.to.push(c);
    }
    out.iter_mut().for_each(|p| p.to.sort_by_key(rank));
    out.sort_by(|a, b| (b.tells, b.sent, b.times, &a.name).cmp(&(a.tells, a.sent, a.times, &b.name)));
    out
}

/// How much was sent, or how often it asked without that: a program that only asks is worth a look too.
fn amount(sent: u64, times: u64) -> String {
    if sent > 0 {
        return winy_common::mft::human(sent);
    }
    tf!("спросила {times}×, данных не видно", "asked {times}×, no data seen", ja: "{times} 回照会、データ送信は未確認", pt: "perguntou {times}×, nenhum dado visto", zh: "查询 {times} 次，未见数据", es: "preguntó {times}×, sin datos vistos", de: "{times}× gefragt, keine Daten gesehen", fr: "a demandé {times}×, aucune donnée vue", tr: "{times}× sordu, veri görülmedi", tw: "查詢 {times} 次，未見資料", ko: "{times}회 조회, 확인된 데이터 없음", uk: "запитала {times}×, даних не видно", id: "bertanya {times}×, tidak ada data terlihat")
}

pub(super) fn summary() -> String {
    match programs(contacts::all()).iter().filter(|p| p.tells).count() {
        0 => about(),
        n => tf!("Отправляют данные об использовании: {n}.", "{n} send usage data.", ja: "{n} 個が利用データを送信しています。", pt: "{n} enviam dados de uso.", zh: "{n} 个程序发送使用数据。", es: "{n} envían datos de uso.", de: "{n} senden Nutzungsdaten.", fr: "{n} envoient des données d’utilisation.", tr: "{n} program kullanım verisi gönderiyor.", tw: "{n} 個程式傳送使用資料。", ko: "{n}개가 사용 데이터를 보냅니다.", uk: "Надсилають дані про використання: {n}.", id: "{n} mengirim data penggunaan."),
    }
}

pub(super) fn usage_text() -> &'static str {
    t!("Данные об использовании, ошибках или для рекламы", "Usage data, error reports or advertising", ja: "利用データ、エラー報告、広告", pt: "Dados de uso, relatórios de erros ou publicidade", zh: "使用数据、错误报告或广告", es: "Datos de uso, informes de errores o publicidad", de: "Nutzungsdaten, Fehlerberichte oder Werbung", fr: "Données d’utilisation, rapports d’erreurs ou publicité", tr: "Kullanım verisi, hata raporu veya reklam", tw: "使用資料、錯誤報告或廣告", ko: "사용 데이터, 오류 보고 또는 광고", uk: "Дані про використання, помилки або для реклами", id: "Data penggunaan, laporan kesalahan, atau iklan")
}

fn group(p: Purpose) -> &'static str {
    match p {
        Purpose::Usage => usage_text(),
        Purpose::Number => t!("Без имени, только по номеру", "By number, without a name", ja: "名前なし（番号のみ）", pt: "Pelo número, sem nome", zh: "仅用数字地址，无名称", es: "Por número, sin nombre", de: "Über die Nummer, ohne Namen", fr: "Par numéro, sans nom", tr: "Adsız, yalnızca numarayla", tw: "僅用數字位址，無名稱", ko: "이름 없이 번호로", uk: "Без імені, лише за номером", id: "Hanya nomor, tanpa nama"),
        Purpose::Needed => t!("Обновления и защита", "Updates and protection", ja: "更新と保護", pt: "Atualizações e proteção", zh: "更新与保护", es: "Actualizaciones y protección", de: "Updates und Schutz", fr: "Mises à jour et protection", tr: "Güncellemeler ve koruma", tw: "更新與保護", ko: "업데이트 및 보호", uk: "Оновлення та захист", id: "Pembaruan dan perlindungan"),
        Purpose::Microsoft => "Microsoft",
        Purpose::Other => t!("Другие адреса", "Other addresses", ja: "その他の接続先", pt: "Outros endereços", zh: "其他地址", es: "Otras direcciones", de: "Andere Adressen", fr: "Autres adresses", tr: "Diğer adresler", tw: "其他位址", ko: "기타 주소", uk: "Інші адреси", id: "Alamat lain"),
    }
}

fn blocked_or_down() -> &'static str {
    t!("Нет ответа", "No answer", ja: "応答なし", pt: "Sem resposta", zh: "无响应", es: "Sin respuesta", de: "Keine Antwort", fr: "Pas de réponse", tr: "Yanıt yok", tw: "無回應", ko: "응답 없음", uk: "Немає відповіді", id: "Tidak ada jawaban")
}

fn details(out: &mut Vec<Row>, p: &Program) {
    let from = out.len();
    let (who, tone) = by(&p.by);
    out.push(Row::State(t!("Кто сделал", "Made by", ja: "作成者", pt: "Feito por", zh: "制作者", es: "Creado por", de: "Hersteller", fr: "Créé par", tr: "Yapan", tw: "製作者", ko: "만든 곳", uk: "Хто зробив", id: "Dibuat oleh").into(), who, tone));
    let mut last = None;
    for c in p.to.iter().take(ADDRESSES) {
        let to = purpose(&c.to);
        // a purpose is said once, above its addresses; what got no answer comes last in it, so the first one tells whether any did
        if last != Some(to) {
            out.push(Row::State(group(to).into(), String::new(), if c.reached && to == Purpose::Usage { Tone::Todo } else { Tone::Off }));
            last = Some(to);
        }
        let name = if c.to.is_empty() { t!("Адреса без имени", "Addresses without a name", ja: "名前のないアドレス", pt: "Endereços sem nome", zh: "无名称的地址", es: "Direcciones sin nombre", de: "Adressen ohne Namen", fr: "Adresses sans nom", tr: "Adsız adresler", tw: "無名稱的位址", ko: "이름 없는 주소", uk: "Адреси без імені", id: "Alamat tanpa nama").to_string() } else { tail(&c.to, 46) };
        out.push(if c.reached {
            Row::Info(format!("\u{2003}{name}"), format!("{}  ·  {}×  ·  {}", winy_common::mft::human(c.sent), c.times.max(1), c.last))
        } else {
            Row::State(format!("\u{2003}{name}"), format!("{}  ·  {}×", blocked_or_down(), c.times), if to == Purpose::Usage { Tone::Good } else { Tone::Off })
        });
    }
    if p.to.len() > ADDRESSES {
        out.push(Row::Info(format!("\u{2003}+{}", p.to.len() - ADDRESSES), String::new()));
    }
    if !p.file.is_empty() {
        out.push(Row::Item(t!("Показать файл в папке…", "Show the file in its folder…", ja: "フォルダーでファイルを表示…", pt: "Mostrar o arquivo na pasta…", zh: "在文件夹中显示文件…", es: "Mostrar el archivo en su carpeta…", de: "Datei im Ordner anzeigen…", fr: "Afficher le fichier dans son dossier…", tr: "Dosyayı klasöründe göster…", tw: "在資料夾中顯示檔案…", ko: "폴더에서 파일 표시…", uk: "Показати файл у папці…", id: "Tampilkan berkas di foldernya…").into(), tail(&p.file, 40), Cmd::NoticeFile(p.file.clone())));
    }
    out[from..].iter_mut().for_each(indent);
}

fn list(out: &mut Vec<Row>, all: &[Program], tells: bool) {
    let guard = OPEN.lock().unwrap();
    for p in all.iter().take(PROGRAMS).filter(|p| p.tells == tells) {
        let open = guard.as_ref().is_some_and(|o| o.contains(&p.name));
        let who = by(&p.by).0;
        out.push(Row::Item(tail(&p.name, 44), format!("{who}  ·  {}", amount(p.sent, p.times)), Cmd::Contact(p.name.clone(), open)));
        if open {
            details(out, p);
        }
    }
}

fn kept() -> Option<bool> {
    Some(contacts::on())
}

pub(super) fn rows() -> Vec<Row> {
    let mut out = vec![Row::Switch(t!("Вести этот список на компьютере", "Keep this list on this PC", ja: "この PC で一覧を記録する", pt: "Manter esta lista neste PC", zh: "在此电脑上记录此列表", es: "Guardar esta lista en este PC", de: "Diese Liste auf diesem PC führen", fr: "Tenir cette liste sur ce PC", tr: "Bu listeyi bu bilgisayarda tut", tw: "在此電腦上記錄此清單", ko: "이 PC에 목록 기록", uk: "Вести цей список на комп’ютері", id: "Simpan daftar ini di PC ini").into(), kept, Op::ContactsKeep)];
    if !crate::rows::topbar_installed() {
        out.push(Row::Info(t!("Список ведёт панель задач Winy: установите её", "The Winy taskbar keeps the list: install it", ja: "一覧は Winy のタスク バーが記録します。インストールしてください", pt: "A barra de tarefas do Winy mantém a lista: instale-a", zh: "列表由 Winy 任务栏记录：请安装它", es: "La barra de tareas de Winy lleva la lista: instálala", de: "Die Winy-Taskleiste führt die Liste: bitte installieren", fr: "La barre des tâches Winy tient la liste : installez-la", tr: "Listeyi Winy görev çubuğu tutar: yükleyin", tw: "清單由 Winy 工作列記錄：請安裝它", ko: "목록은 Winy 작업 표시줄이 기록합니다. 설치하세요", uk: "Список веде панель завдань Winy: установіть її", id: "Taskbar Winy yang menyimpan daftarnya: pasang dulu").into(), String::new()));
    }
    let all = programs(contacts::all());
    if all.is_empty() {
        out.push(Row::Info(t!("Пока ничего. Первые записи появятся примерно через минуту работы панели Winy", "Nothing yet. The first entries come about a minute after the Winy bar has started", ja: "まだ何もありません。Winy バーの起動から約 1 分後に最初の記録が表示されます", pt: "Nada ainda. As primeiras entradas surgem cerca de um minuto após a barra do Winy iniciar", zh: "暂无内容。Winy 任务栏启动约一分钟后会出现第一批记录", es: "Nada todavía. Las primeras entradas aparecen un minuto después de iniciarse la barra de Winy", de: "Noch nichts. Die ersten Einträge kommen etwa eine Minute nach dem Start der Winy-Leiste", fr: "Rien pour l’instant. Les premières entrées arrivent environ une minute après le démarrage de la barre Winy", tr: "Henüz bir şey yok. İlk kayıtlar Winy çubuğu başladıktan yaklaşık bir dakika sonra gelir", tw: "目前沒有內容。Winy 工作列啟動約一分鐘後會出現第一批記錄", ko: "아직 없습니다. Winy 표시줄이 시작되고 약 1분 뒤 첫 기록이 나타납니다", uk: "Поки нічого. Перші записи з’являться приблизно через хвилину роботи панелі Winy", id: "Belum ada. Catatan pertama muncul sekitar semenit setelah bilah Winy berjalan").into(), String::new()));
    }
    if all.iter().any(|p| p.tells) {
        out.push(Row::Header(usage_text().into()));
        list(&mut out, &all, true);
    }
    if all.iter().any(|p| !p.tells) {
        out.push(Row::Header(t!("Все остальные", "Everything else", ja: "その他すべて", pt: "Todo o resto", zh: "其他所有程序", es: "Todo lo demás", de: "Alles andere", fr: "Tout le reste", tr: "Diğer her şey", tw: "其他所有程式", ko: "그 밖의 모든 것", uk: "Усе інше", id: "Yang lainnya").into()));
        list(&mut out, &all, false);
    }
    out.push(Row::Header(super::sensors::not_shown().into()));
    if !all.is_empty() {
        out.insert(1, Row::Item(t!("Очистить список", "Clear the list", ja: "一覧を消去", pt: "Limpar a lista", zh: "清空列表", es: "Vaciar la lista", de: "Liste leeren", fr: "Vider la liste", tr: "Listeyi temizle", tw: "清除清單", ko: "목록 지우기", uk: "Очистити список", id: "Kosongkan daftar").into(), String::new(), Cmd::ContactsClear));
    }
    out.extend([
        t!("Что именно отправлено: данные зашифрованы, видны только адрес и объём", "What exactly was sent: it is encrypted, only the address and the amount can be seen", ja: "送信内容そのもの：暗号化されているため、分かるのは接続先と量だけです", pt: "O que exatamente foi enviado: está criptografado, só se veem o endereço e a quantidade", zh: "具体发送了什么：内容已加密，只能看到地址和数量", es: "Qué se envió exactamente: va cifrado, solo se ven la dirección y la cantidad", de: "Was genau gesendet wurde: Es ist verschlüsselt, nur Adresse und Menge sind sichtbar", fr: "Ce qui a été envoyé exactement : c’est chiffré, seules l’adresse et la quantité sont visibles", tr: "Tam olarak ne gönderildiği: şifrelidir, yalnızca adres ve miktar görülür", tw: "具體傳送了什麼：內容已加密，只能看到位址和數量", ko: "정확히 무엇을 보냈는지: 암호화되어 주소와 양만 보입니다", uk: "Що саме надіслано: дані зашифровані, видно лише адресу й обсяг", id: "Apa persisnya yang dikirim: isinya terenkripsi, hanya alamat dan jumlahnya yang terlihat"),
        t!("Сайты, которые вы открываете в браузере: их Winy намеренно не записывает", "Sites that you open in a browser: Winy leaves them out on purpose", ja: "ブラウザーで開いたサイト：Winy は意図的に記録しません", pt: "Sites que você abre no navegador: o Winy os deixa de fora de propósito", zh: "您在浏览器中打开的网站：Winy 有意不记录", es: "Los sitios que abres en el navegador: Winy los omite a propósito", de: "Seiten, die Sie im Browser öffnen: Winy lässt sie absichtlich weg", fr: "Les sites que vous ouvrez dans un navigateur : Winy les omet volontairement", tr: "Tarayıcıda açtığınız siteler: Winy bunları bilerek kaydetmez", tw: "您在瀏覽器中開啟的網站：Winy 刻意不記錄", ko: "브라우저에서 여는 사이트: Winy는 일부러 기록하지 않습니다", uk: "Сайти, які ви відкриваєте в браузері: Winy навмисно їх не записує", id: "Situs yang Anda buka di browser: Winy sengaja tidak mencatatnya"),
        t!("Список опирается на отчёт самой Windows. Независимо проверить можно только на роутере", "The list rests on what Windows itself reports. Only a router can check that independently", ja: "この一覧は Windows 自身の報告に基づきます。独立して確認できるのはルーターだけです", pt: "A lista se baseia no que o próprio Windows informa. Só um roteador pode verificar isso de forma independente", zh: "此列表依据 Windows 自身的报告。只有路由器能独立核实", es: "La lista se basa en lo que informa el propio Windows. Solo un router puede comprobarlo de forma independiente", de: "Die Liste beruht auf dem, was Windows selbst meldet. Unabhängig prüfen kann das nur ein Router", fr: "La liste repose sur ce que Windows déclare lui-même. Seul un routeur peut le vérifier de façon indépendante", tr: "Liste, Windows’un kendi bildirdiklerine dayanır. Bunu bağımsız olarak yalnızca bir yönlendirici doğrulayabilir", tw: "此清單依據 Windows 本身的報告。只有路由器能獨立查核", ko: "이 목록은 Windows 자체 보고를 바탕으로 합니다. 독립적으로 확인할 수 있는 것은 라우터뿐입니다", uk: "Список спирається на звіт самої Windows. Незалежно перевірити можна лише на роутері", id: "Daftar ini bersandar pada laporan Windows sendiri. Hanya router yang bisa memeriksanya secara terpisah"),
    ].map(|s| Row::Info(s.into(), String::new())));
    out
}

pub(crate) fn contact(name: &str) {
    let mut guard = OPEN.lock().unwrap();
    let open = guard.get_or_insert_default();
    if !open.remove(name) {
        open.insert(name.into());
    }
}

pub(crate) fn contacts_clear() {
    contacts::clear();
}

pub(crate) fn contacts_keep() {
    if !contacts::set_on(!contacts::on()) {
        note(blocked_text());
    }
}

/// The card's picture: a globe.
pub(super) unsafe fn globe(g: *mut windows_sys::Win32::Graphics::GdiPlus::GpGraphics, pen: *mut windows_sys::Win32::Graphics::GdiPlus::GpPen, ax: &dyn Fn(f32) -> f32, ay: &dyn Fn(f32) -> f32, k: f32) {
    unsafe {
        super::icons::stroke_arc(g, pen, ax(12.0), ay(12.0), 8.6 * k, 0.0, 360.0, true);
        super::icons::stroke_poly(g, pen, &[(ax(3.4), ay(12.0)), (ax(20.6), ay(12.0))], false);
        // the two meridians: parts of wide circles through the poles
        super::icons::stroke_arc(g, pen, ax(18.8), ay(12.0), 11.0 * k, 128.6, 102.8, false);
        super::icons::stroke_arc(g, pen, ax(5.2), ay(12.0), 11.0 * k, 308.6, 102.8, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(program: &str, to: &str, sent: u64, reached: bool) -> Contact {
        Contact { program: program.into(), file: r"C:\x.exe".into(), by: "+Microsoft Windows".into(), to: to.into(), times: 1, sent, reached, ..Contact::default() }
    }

    #[test]
    fn who_sends_usage_data_stands_first_however_it_is_signed() {
        let all = programs(vec![c("big.exe", "files.example.com", 9_000_000, true), c("svchost.exe (DiagTrack)", "www.microsoft.com", 5, true), c("svchost.exe (DiagTrack)", "v10.events.data.microsoft.com", 1, true), c("quiet.exe", "v10.events.data.microsoft.com", 0, false)]);
        assert_eq!(all.iter().map(|p| (p.name.as_str(), p.tells)).collect::<Vec<_>>(), [("svchost.exe (DiagTrack)", true), ("big.exe", false), ("quiet.exe", false)]);
        assert_eq!(all[0].to[0].to, "v10.events.data.microsoft.com");
        let mixed = programs(vec![c("a.exe", "time.windows.com", 9, true), c("a.exe", "telemetry.microsoft.com", 0, false), c("a.exe", "v10.events.data.microsoft.com", 5, true)]);
        let order: Vec<&str> = mixed[0].to.iter().map(|x| x.to.as_str()).collect();
        assert_eq!(order, ["v10.events.data.microsoft.com", "telemetry.microsoft.com", "time.windows.com"], "a blocked address stays in its group");
        let mut out = vec![];
        details(&mut out, &all[2]);
        assert!(out.iter().any(|r| matches!(r, Row::State(_, _, Tone::Good))), "what is blocked is good news");
        assert!(matches!(&out[0], Row::State(_, who, Tone::Off) if who == "Microsoft Windows"), "a signature alone is not");
    }
}
