//! Defender's own log: what it found lately, and whether a scan found something. An exit code alone does not say that: for
//! MpCmdRun it is the same whether nothing was there or something was found and removed.
use super::*;
use std::sync::atomic::Ordering::SeqCst;

#[derive(Debug, PartialEq)]
pub(super) struct Threat {
    pub(super) name: String,
    /// As the log has it, in UTC.
    pub(super) time: String,
    /// The day here.
    pub(super) date: String,
    pub(super) action: String,
    pub(super) quarantined: bool,
    pub(super) path: String,
}

pub(super) enum Log {
    /// Windows gave no answer: that is not "nothing found".
    Failed,
    List(Vec<Threat>),
}

/// None until it is read (again).
pub(super) static LOG: Mutex<Option<Log>> = Mutex::new(None);
static READING: AtomicBool = AtomicBool::new(false);
/// How the last scan ended, for as long as the window is open.
pub(super) static LAST: Mutex<Option<String>> = Mutex::new(None);

/// What a scan found that was not known before.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Found {
    Nothing,
    Some(usize),
    Unknown,
}

/// A value of an event, without its XML.
fn data(event: &str, name: &str) -> String {
    let start = format!("<Data Name='{name}'>");
    let v = event.split_once(&start).and_then(|x| x.1.split_once("</Data>")).map_or("", |x| x.0);
    v.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// The number in `<name ...>123</name>`.
fn number(event: &str, name: &str) -> Option<u64> {
    event.split_once(&format!("<{name}"))?.1.split_once('>')?.1.split_once('<')?.0.trim().parse().ok()
}

/// The log has a number for it, and its name only as another number (`%%809`). Empty: nothing was done yet, or nobody knows.
fn action(id: &str) -> String {
    match id {
        "1" => t!("Вылечено", "Cleaned", ja: "駆除しました", pt: "Limpo", zh: "已清除", es: "Limpiado", de: "Bereinigt", fr: "Nettoyé", tr: "Temizlendi", tw: "已清除", ko: "치료됨", uk: "Вилікувано", id: "Dibersihkan"),
        "2" => t!("В карантине", "In quarantine", ja: "検疫しました", pt: "Em quarentena", zh: "已隔离", es: "En cuarentena", de: "In Quarantäne", fr: "En quarantaine", tr: "Karantinada", tw: "已隔離", ko: "격리됨", uk: "У карантині", id: "Dikarantina"),
        "3" => t!("Удалено", "Removed", ja: "削除しました", pt: "Removido", zh: "已删除", es: "Eliminado", de: "Entfernt", fr: "Supprimé", tr: "Kaldırıldı", tw: "已移除", ko: "제거됨", uk: "Видалено", id: "Dihapus"),
        "6" => t!("Разрешено", "Allowed", ja: "許可しました", pt: "Permitido", zh: "已允许", es: "Permitido", de: "Zugelassen", fr: "Autorisé", tr: "İzin verildi", tw: "已允許", ko: "허용됨", uk: "Дозволено", id: "Diizinkan"),
        "10" => t!("Заблокировано", "Blocked", ja: "ブロックしました", pt: "Bloqueado", zh: "已阻止", es: "Bloqueado", de: "Blockiert", fr: "Bloqué", tr: "Engellendi", tw: "已封鎖", ko: "차단됨", uk: "Заблоковано", id: "Diblokir"),
        _ => "",
    }
    .into()
}

/// The newest detections out of `wevtutil ... /f:xml` (newest event first; one detection logs several events).
pub(super) fn parse(xml: &str) -> Vec<Threat> {
    let (mut seen, mut out) = (vec![], vec![]);
    for event in xml.split("<Event ").skip(1) {
        let id = data(event, "Detection ID");
        if id.is_empty() || seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let time = data(event, "Detection Time"); // 2026-12-10T13:31:22.123Z
        let digits: String = time.chars().take(19).filter(char::is_ascii_digit).collect();
        let date = if let Full::On(day) = full_scan(&format!("{digits}.000000+000")) { day } else { time.chars().take(10).collect() };
        let path = data(event, "Path");
        // one detection may list several things ("file:_a; process:_..."): the first is the file
        let first = path.split("; ").next().unwrap_or("");
        let path = first.split_once(":_").map_or(first, |x| x.1).to_string();
        out.push(Threat { name: data(event, "Threat Name"), time, date, action: action(&data(event, "Action ID")), quarantined: data(event, "Action ID") == "2", path });
    }
    out
}

/// "Nothing" only when the log also has the end of the scan (1001): else it was not written, or may not be read.
fn found(xml: &str) -> Found {
    let (mut ids, mut ended) = (vec![], false);
    for event in xml.split("<Event ").skip(1) {
        match number(event, "EventID") {
            Some(1001) => ended = true,
            // 1117 is what was done about one, maybe an older one. Whichever part of Defender saw it: real-time protection can be
            // there first, when the scan opens the file
            Some(1116) => {
                let id = data(event, "Detection ID");
                if !id.is_empty() && !ids.contains(&id) {
                    ids.push(id);
                }
            }
            _ => {}
        }
    }
    match ids.len() {
        0 if ended => Found::Nothing,
        0 => Found::Unknown,
        n => Found::Some(n),
    }
}

/// None when Windows gave no answer.
fn query(which: &str, most: u32) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let exe = std::path::PathBuf::from(winy_common::launch::windows_dir()).join(r"System32\wevtutil.exe");
    let (which, most) = (format!("/q:{which}"), format!("/c:{most}"));
    let args = ["qe", "Microsoft-Windows-Windows Defender/Operational", &which, &most, "/rd:true", "/f:xml", "/uni:true"];
    let out = std::process::Command::new(exe).args(args).creation_flags(NO_WINDOW).output().ok().filter(|o| o.status.success())?;
    let wide: Vec<u16> = out.stdout.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    Some(String::from_utf16_lossy(&wide))
}

/// What MpCmdRun itself says: "Scanning C:\x found 1 threats." None: nothing of that kind.
fn printed(out: &str) -> Option<usize> {
    out.to_lowercase().split("found ").skip(1).filter_map(|s| s.split_once(" threat")?.0.trim().parse().ok()).max()
}

/// The log can lack one that it has already, or that comes late: then the program's own words count.
fn both(log: Found, printed: Option<usize>) -> Found {
    match (log, printed.unwrap_or(0)) {
        (log, 0) => log,
        (Found::Some(n), m) => Found::Some(n.max(m)),
        (_, m) => Found::Some(m),
    }
}

/// Runs a scan to its end: whether its exit code was 0, and what it found.
pub(super) fn scan(args: &[String]) -> (bool, Found) {
    use std::os::windows::process::CommandExt;
    let mark = mark();
    let out = std::process::Command::new(super::defender::tool()).args(args).creation_flags(NO_WINDOW).output();
    let (ok, text) = out.map_or((false, String::new()), |o| (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned()));
    (ok, both(after(mark), printed(&text)))
}

/// The number of the newest event: what a scan adds is above it. By number, since a clock can jump.
fn mark() -> Option<u64> {
    query("*", 1).map(|xml| number(&xml, "EventRecordID").unwrap_or(0))
}

/// What came after `mark`. The log can be a moment late: asked until it says the same twice.
fn after(mark: Option<u64>) -> Found {
    let Some(mark) = mark else { return Found::Unknown };
    let mut last = Found::Unknown;
    for _ in 0..6 {
        std::thread::sleep(std::time::Duration::from_secs(1));
        let now = query(&format!("*[System[(EventID=1001 or EventID=1116) and EventRecordID>{mark}]]"), 200).map_or(Found::Unknown, |x| found(&x));
        if now == last && now != Found::Unknown {
            break;
        }
        last = now;
    }
    last
}

/// How a scan ended, in words. `ok`: its exit code was 0.
pub(super) fn said(ok: bool, found: Found) -> String {
    match (ok, found) {
        (true, Found::Nothing) => t!("Готово: угроз не найдено", "Done: no threats found", ja: "完了: 脅威は見つかりませんでした", pt: "Concluído: nenhuma ameaça encontrada", zh: "完成：未发现威胁", es: "Listo: no se encontraron amenazas", de: "Fertig: keine Bedrohungen gefunden", fr: "Terminé : aucune menace détectée", tr: "Tamamlandı: tehdit bulunamadı", tw: "完成：未發現威脅", ko: "완료: 위협이 없습니다", uk: "Готово: загроз не виявлено", id: "Selesai: tidak ada ancaman").into(),
        (true, Found::Some(n)) => tf!("Готово. Найдено угроз: {n}. Подробности в журнале защиты", "Done. Threats found: {n}. See Protection history", ja: "完了。見つかった脅威: {n}。保護の履歴をご覧ください", pt: "Concluído. Ameaças encontradas: {n}. Veja o Histórico de proteção", zh: "完成。发现威胁：{n}。请查看保护历史记录", es: "Listo. Amenazas encontradas: {n}. Consulta el Historial de protección", de: "Fertig. Gefundene Bedrohungen: {n}. Siehe Schutzverlauf", fr: "Terminé. Menaces trouvées : {n}. Voir l’Historique de protection", tr: "Tamamlandı. Bulunan tehdit: {n}. Koruma geçmişine bakın", tw: "完成。發現威脅：{n}。請查看保護歷程記錄", ko: "완료. 발견된 위협: {n}. 보호 기록을 확인하세요", uk: "Готово. Знайдено загроз: {n}. Подробиці в журналі захисту", id: "Selesai. Ancaman ditemukan: {n}. Lihat Riwayat perlindungan"),
        (true, Found::Unknown) => t!("Проверка закончена. Если Defender что-то нашёл, это есть в журнале защиты", "The scan is over. If Defender found something, it is in Protection history", ja: "スキャンが終わりました。何か見つかった場合は保護の履歴にあります", pt: "A verificação terminou. Se o Defender encontrou algo, está no Histórico de proteção", zh: "扫描已结束。如果 Defender 发现了什么，会在保护历史记录中", es: "El examen terminó. Si Defender encontró algo, está en el Historial de protección", de: "Die Überprüfung ist beendet. Falls Defender etwas gefunden hat, steht es im Schutzverlauf", fr: "L’analyse est terminée. Si Defender a trouvé quelque chose, c’est dans l’Historique de protection", tr: "Tarama bitti. Defender bir şey bulduysa Koruma geçmişinde yer alır", tw: "掃描已結束。如果 Defender 發現了什麼，會在保護歷程記錄中", ko: "검사가 끝났습니다. Defender가 찾은 것이 있으면 보호 기록에 있습니다", uk: "Перевірку закінчено. Якщо Defender щось знайшов, це є в журналі захисту", id: "Pemindaian selesai. Kalau Defender menemukan sesuatu, ada di Riwayat perlindungan").into(),
        (false, Found::Some(n)) => tf!("Найдено угроз: {n}. Возможно, Defender ждёт вас: откройте журнал защиты", "Threats found: {n}. Defender may need you: see Protection history", ja: "見つかった脅威: {n}。対応が必要かもしれません。保護の履歴をご覧ください", pt: "Ameaças encontradas: {n}. O Defender pode precisar de você: veja o Histórico de proteção", zh: "发现威胁：{n}。Defender 可能需要您处理：请查看保护历史记录", es: "Amenazas encontradas: {n}. Defender puede necesitarte: consulta el Historial de protección", de: "Gefundene Bedrohungen: {n}. Defender braucht Sie vielleicht: siehe Schutzverlauf", fr: "Menaces trouvées : {n}. Defender a peut-être besoin de vous : voir l’Historique de protection", tr: "Bulunan tehdit: {n}. Defender sizi bekliyor olabilir: Koruma geçmişine bakın", tw: "發現威脅：{n}。Defender 可能需要您處理：請查看保護歷程記錄", ko: "발견된 위협: {n}. 확인이 필요할 수 있습니다: 보호 기록을 보세요", uk: "Знайдено загроз: {n}. Можливо, Defender чекає на вас: відкрийте журнал захисту", id: "Ancaman ditemukan: {n}. Defender mungkin butuh Anda: lihat Riwayat perlindungan"),
        (false, _) => failed().into(),
    }
}

pub(super) fn failed() -> &'static str {
    t!("Не получилось или найдены угрозы: откройте окно защиты", "Failed or threats found: open the protection window", ja: "失敗したか脅威が見つかりました: 保護の画面を開いてください", pt: "Falhou ou há ameaças: abra a janela de proteção", zh: "失败或发现威胁：请打开保护窗口", es: "Error o amenazas: abre la ventana de protección", de: "Fehlgeschlagen oder Bedrohungen gefunden: Schutzfenster öffnen", fr: "Échec ou menaces détectées : ouvrez la fenêtre de protection", tr: "Başarısız ya da tehdit bulundu: koruma penceresini açın", tw: "失敗或發現威脅：請開啟保護視窗", ko: "실패했거나 위협이 있습니다: 보호 창을 여세요", uk: "Не вдалося або знайдено загрози: відкрийте вікно захисту", id: "Gagal atau ada ancaman: buka jendela perlindungan")
}

pub(super) fn read() {
    if READING.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let log = query("*[System[(EventID=1116 or EventID=1117)]]", 100).map_or(Log::Failed, |x| Log::List(parse(&x)));
        *LOG.lock().unwrap() = Some(log);
        READING.store(false, SeqCst);
        ping();
    });
}

/// How many of them are of the day `since` or later.
pub(super) fn recent(list: &[Threat], since: &str) -> usize {
    list.iter().filter(|t| t.date.as_str() >= since).count()
}

const SEEN: &str = "detections-read.txt";

/// The page shows them: the overview need not send anybody here for these any more.
pub(super) fn seen(list: &[Threat]) {
    if let Some(newest) = list.iter().map(|t| &t.time).max() {
        winy_common::known::replace(SEEN, [newest.clone()]);
    }
}

/// How many of them since that day nobody has looked at.
pub(super) fn unseen(list: &[Threat], since: &str) -> usize {
    newer(list, since, winy_common::known::lines(SEEN).iter().max().map_or("", |s| s))
}

fn newer(list: &[Threat], since: &str, seen: &str) -> usize {
    list.iter().filter(|t| t.date.as_str() >= since && t.time.as_str() > seen).count()
}

/// When Defender last looked at the whole PC.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum Full {
    /// Another antivirus is in charge, or Windows does not say.
    #[default]
    Unknown,
    Never,
    On(String),
}

/// A date of WMI, "20261210133122.000000+000": the last part is how many minutes the clock in it is ahead of UTC. The day here.
pub(super) fn full_scan(cim: &str) -> Full {
    use windows::Win32::{Foundation::SYSTEMTIME, System::Time::SystemTimeToTzSpecificLocalTime};
    let n = |from: usize, len: usize| cim.get(from..from + len).filter(|s| s.bytes().all(|b| b.is_ascii_digit())).and_then(|s| s.parse::<u16>().ok());
    let read = || Some((n(0, 4)?, n(4, 2)?, n(6, 2)?, n(8, 2)?, n(10, 2)?, n(12, 2)?, cim.get(21..)?.parse::<i32>().ok()?));
    let Some((y, m, d, h, min, s, ahead)) = read().filter(|t| (1..=12).contains(&t.1) && (1..=31).contains(&t.2)) else { return Full::Unknown };
    if y < 2000 {
        return Full::Never; // how Windows writes that
    }
    let mut t = SYSTEMTIME { wYear: y, wMonth: m, wDay: d, wHour: h, wMinute: min, wSecond: s, ..Default::default() };
    if ahead == 0 {
        let utc = t;
        if unsafe { SystemTimeToTzSpecificLocalTime(None, &utc, &mut t) }.is_err() {
            return Full::Unknown;
        }
    }
    Full::On(format!("{}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay))
}

/// Behind "Full scan", in front of how long it takes. A fact and no warning: many people never run one.
pub(super) fn last_full(full: &Full) -> Option<String> {
    match full {
        Full::Unknown => None,
        Full::Never => Some(t!("Последняя: Defender о такой не знает", "Last one: never, as far as Defender knows", ja: "前回: なし（Defender の記録上）", pt: "Última: nunca, pelo que o Defender sabe", zh: "上次：从未（据 Defender 记录）", es: "Última: nunca, que Defender sepa", de: "Letzte: noch nie, soweit Defender weiß", fr: "Dernière : jamais, d’après Defender", tr: "Son: Defender’ın bildiği kadarıyla hiç", tw: "上次：從未（據 Defender 記錄）", ko: "마지막: 없음 (Defender 기록 기준)", uk: "Остання: Defender про таку не знає", id: "Terakhir: belum pernah, sejauh catatan Defender").into()),
        Full::On(day) => Some(tf!("Последняя: {day}", "Last one: {day}", ja: "前回: {day}", pt: "Última: {day}", zh: "上次：{day}", es: "Última: {day}", de: "Letzte: {day}", fr: "Dernière : {day}", tr: "Son: {day}", tw: "上次：{day}", ko: "마지막: {day}", uk: "Остання: {day}", id: "Terakhir: {day}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(number: u32, id: &str, action: &str) -> String {
        format!("<Event xmlns='x'><System><EventID>{number}</EventID><EventRecordID>77</EventRecordID></System><EventData><Data Name='Detection ID'>{id}</Data><Data Name='Detection Time'>2026-12-10T13:31:22Z</Data><Data Name='Threat Name'>Trojan:A&amp;B</Data><Data Name='Path'>file:_C:\\x.dll; process:_pid:1</Data><Data Name='Action ID'>{}</Data><Data Name='Action Name'>%%809</Data></EventData></Event>", if action == "Quarantine" { 2 } else { 9 })
    }

    #[test]
    fn one_row_per_detection_with_its_latest_action() {
        let got = parse(&(event(1117, "1", "Quarantine") + &event(1116, "1", "Not Applicable") + &event(1117, "2", "Remove")));
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], Threat { name: "Trojan:A&B".into(), time: "2026-12-10T13:31:22Z".into(), date: got[0].date.clone(), action: action("2"), quarantined: true, path: r"C:\x.dll".into() });
        assert!(parse("").is_empty());
        assert_eq!(full_scan("20261210133122.000000+000"), Full::On(got[0].date.clone()), "the day where this runs");
        assert!(!got[0].action.is_empty() && got[1].action.is_empty(), "nothing was done about the second one yet");
        assert_eq!((recent(&got, "2026-12-10"), recent(&got, "2026-12-12")), (2, 0));
        assert_eq!((newer(&got, "2026-12-10", ""), newer(&got, "2026-12-10", "2026-12-10T13:31:22Z")), (2, 0), "looked at");
    }

    #[test]
    fn a_scan_that_removed_something_did_not_find_nothing() {
        let end = event(1001, "", "");
        assert_eq!(found(&end), Found::Nothing);
        assert_eq!(found(&(event(1117, "1", "Quarantine") + &end + &event(1116, "1", "") + &event(1116, "2", ""))), Found::Some(2));
        let live = event(1116, "3", "").replace("<EventData>", "<EventData><Data Name='Source ID'>3</Data>");
        assert_eq!(found(&(event(1117, "1", "Quarantine") + &live + &end)), Found::Some(1), "an older one, and one that real-time protection saw first");
        assert_eq!(found(&(event(1117, "1", "Quarantine") + &end)), Found::Nothing);
        let out = |s: &str| printed(&format!("Scan starting...\r\nScan finished.\r\nScanning C:\\a found {s} threats.\r\n"));
        assert_eq!((out("1"), out("no"), printed("Scan finished."), out("12")), (Some(1), None, None, Some(12)));
        for (log, out, what) in [(Found::Nothing, Some(1), Found::Some(1)), (Found::Unknown, Some(2), Found::Some(2)), (Found::Some(3), Some(1), Found::Some(3)), (Found::Nothing, None, Found::Nothing), (Found::Unknown, None, Found::Unknown)] {
            assert_eq!(both(log, out), what, "{log:?} {out:?}");
        }
        assert_eq!((found(""), found(&event(1000, "", ""))), (Found::Unknown, Found::Unknown), "the end of the scan is missing");
        assert_eq!(number(&end, "EventRecordID"), Some(77));
        let none = said(true, Found::Nothing);
        for (ok, f) in [(true, Found::Some(1)), (true, Found::Unknown), (false, Found::Some(1)), (false, Found::Nothing), (false, Found::Unknown)] {
            assert_ne!(said(ok, f), none, "{ok} {f:?}");
        }
        assert!(said(true, Found::Some(3)).contains('3'));
    }

    #[test]
    fn the_day_of_the_last_full_scan() {
        assert_eq!(full_scan("20261210133122.000000+420"), Full::On("2026-12-10".into()), "the clock of the PC");
        assert!(matches!(full_scan("20261210120000.000000+000"), Full::On(d) if d.starts_with("2026-12-1")));
        assert_eq!(full_scan("16010101000000.000000+000"), Full::Never);
        for bad in ["", "2026", "20261310133122.000000+000", "2026121013312x.000000+000", "20261210133122.000000"] {
            assert_eq!(full_scan(bad), Full::Unknown, "{bad}");
        }
        assert!(last_full(&Full::Unknown).is_none() && last_full(&Full::Never).is_some());
    }

    /// For scripts/test-live.ps1, which sets another time zone: the day of `event` there.
    #[test]
    #[ignore = "needs a time zone"]
    fn live_the_day_is_the_one_here() {
        assert_eq!(parse(&event(1116, "1", ""))[0].date, std::env::var("WINY_DAY").unwrap());
    }

    /// For scripts/test-live.ps1: Defender scans the folder %WINY_SCAN%, and %WINY_FOUND% is what it has to find.
    #[test]
    #[ignore = "runs Defender"]
    fn live_a_scan_says_what_it_found() {
        use super::super::wmi::{wmi_connect_ns, wmi_first, wmi_is_null, wmi_str};
        let (dir, want) = (std::env::var("WINY_SCAN").unwrap(), std::env::var("WINY_FOUND").unwrap());
        let before = mark();
        assert!(before.is_some_and(|m| m > 0), "{before:?}");
        let (ok, found) = scan(&["-Scan", "-ScanType", "3", "-File", &dir].map(String::from));
        println!("{}", said(ok, found));
        let did = query(&format!("*[System[EventRecordID>{}]]", before.unwrap()), 20).unwrap_or_default();
        did.split("<Event ").skip(1).for_each(|e| println!("{:?}: source {}, action {} is {}", number(e, "EventID"), data(e, "Source ID"), data(e, "Action ID"), data(e, "Action Name")));
        // not "ok" with a find: Defender has not put it away yet, and the text says so
        assert_eq!(format!("{found:?}"), want);
        assert!(ok || matches!(found, Found::Some(_)), "{found:?}");
        let now = wmi_first(&wmi_connect_ns(DEFENDER_NS).unwrap(), "SELECT FullScanEndTime FROM MSFT_MpComputerStatus").unwrap();
        let day = wmi_str(&now, "FullScanEndTime");
        println!("last full scan: {day:?}");
        assert!(wmi_is_null(&now, "FullScanEndTime") || full_scan(&day.unwrap()) != Full::Unknown);
    }
}
