//! Security home grid: card definitions, responsive layout, hit-testing, and clicks.

use super::defender::{def_snapshot, open_uri, read_defender};
use super::history::Log;
use super::ops::hvci_needs_restart;
use super::status::{
    fw_domain, fw_private, fw_public, health_code, hvci_on, hvci_running, smartscreen_on,
};
use super::*;

// ---------- "Security at a glance" card grid ----------

pub(super) fn recent_detections_text(n: usize) -> String {
    match n {
        0 => t!("Недавних угроз не найдено.", "No recent detections.", ja: "最近の検出はありません。", pt: "Nenhuma detecção recente.", zh: "没有最近的检测。", es: "No hay detecciones recientes.", de: "Keine aktuellen Erkennungen.", fr: "Aucune détection récente.", tr: "Yakın zamanda algılama yok.", tw: "沒有近期的偵測項目。", ko: "최근 탐지 항목이 없습니다.", uk: "Нещодавніх загроз не знайдено.", id: "Tidak ada temuan baru-baru ini.").to_string(),
        1 => t!("1 недавняя запись.", "1 recent detection.", ja: "最近の検出: 1 件。", pt: "1 detecção recente.", zh: "最近 1 条检测。", es: "1 detección reciente.", de: "1 aktuelle Erkennung.", fr: "1 détection récente.", tr: "1 yakın algılama.", tw: "近期 1 筆偵測。", ko: "최근 탐지 1건.", uk: "1 нещодавнє виявлення.", id: "1 temuan baru-baru ini.").to_string(),
        n => tf!("Недавних записей: {}.", "{} recent detections.", ja: "最近の検出: {} 件。", pt: "{} detecções recentes.", zh: "最近 {} 条检测。", es: "{} detecciones recientes.", de: "{} aktuelle Erkennungen.", fr: "{} détections récentes.", tr: "{} yakın algılama.", tw: "近期 {} 筆偵測。", ko: "최근 탐지 {}건.", uk: "Нещодавніх виявлень: {}.", id: "{} temuan baru-baru ini.", n),
    }
}

/// Something may have changed: the next paint reads the cards again.
pub(crate) fn stale() {
    CARDS.set(None);
}

/// The cards from left to right, by their place in `cards`, which is also the number of their picture. Lending is in the first row
/// at every width: as the last one nobody found it.
const ORDER: [usize; CARDS_N] = [0, 13, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];

/// Each with the number of its picture.
pub(super) fn shown_cards() -> Rc<Vec<(usize, CardInfo)>> {
    if let Some(c) = CARDS.with_borrow(Clone::clone) {
        return c;
    }
    let mut all: Vec<Option<CardInfo>> = cards().into_iter().map(Some).collect();
    let c = Rc::new(ORDER.into_iter().filter_map(|i| Some((i, all.get_mut(i)?.take()?))).collect::<Vec<_>>());
    CARDS.set(Some(c.clone()));
    c
}

/// The one line of the overview about security.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Glance {
    Good,
    /// So many things of the last days that a person should see. No fault of the PC, so no warning colour.
    Look(usize),
    Bad,
}

/// For how many days something counts as new.
const LATELY: u64 = 7;

fn glance(bad: bool, look: usize) -> Glance {
    match look {
        _ if bad => Glance::Bad,
        0 => Glance::Good,
        n => Glance::Look(n),
    }
}

/// None until Defender and its log have answered.
pub(crate) fn at_a_glance() -> Option<Glance> {
    let list = cards();
    def_snapshot()?;
    let since = winy_common::notices::day(LATELY);
    let found = match history::LOG.lock().unwrap().as_ref()? {
        Log::List(l) => history::unseen(l, &since),
        Log::Failed => 0,
    };
    let bad = list.iter().any(|c| c.badge == Badge::Warn && !matches!(c.target, CardTarget::View(SecView::History | SecView::Notices | SecView::Contacts)));
    Some(glance(bad, found + notices::to_look(&winy_common::notices::unread(), &since)))
}

pub(super) fn cards() -> Vec<CardInfo> {
    if def_snapshot().is_none() {
        read_defender();
    }
    if history::LOG.lock().unwrap().is_none() {
        history::read();
    }
    let def = def_snapshot().unwrap_or_default();
    let av_ok = health_code(4).is_none_or(|c| c == 0) && def.realtime.unwrap_or(true);
    let fw_all = [fw_domain(), fw_private(), fw_public()];
    let fw_ok = health_code(1).is_none_or(|c| c == 0) && fw_all.iter().all(|x| *x != Some(false));
    let ss_on = smartscreen_on() != Some(false);
    let pua_enabled = pua_on();
    let edge_on = edge_smartscreen_on() != Some(false);
    let app_ok = ss_on && edge_on && pua_enabled != Some(false);
    let app_sub = if !ss_on {
        t!("SmartScreen для приложений выключен.", "SmartScreen for apps is off.", ja: "アプリの SmartScreen がオフです。", pt: "O SmartScreen para aplicativos está desativado.", zh: "应用 SmartScreen 已关闭。", es: "SmartScreen para aplicaciones está desactivado.", de: "SmartScreen für Apps ist aus.", fr: "SmartScreen pour les applications est désactivé.", tr: "Uygulamalar için SmartScreen kapalı.", tw: "應用程式的 SmartScreen 已關閉。", ko: "앱 SmartScreen이 꺼져 있습니다.", uk: "SmartScreen для програм вимкнено.", id: "SmartScreen untuk aplikasi nonaktif.")
    } else if !edge_on {
        t!("SmartScreen для Microsoft Edge выключен.", "SmartScreen for Microsoft Edge is off.", ja: "Microsoft Edge の SmartScreen がオフです。", pt: "O SmartScreen para Microsoft Edge está desativado.", zh: "Microsoft Edge 的 SmartScreen 已关闭。", es: "SmartScreen para Microsoft Edge está desactivado.", de: "SmartScreen für Microsoft Edge ist aus.", fr: "SmartScreen pour Microsoft Edge est désactivé.", tr: "Microsoft Edge için SmartScreen kapalı.", tw: "Microsoft Edge 的 SmartScreen 已關閉。", ko: "Microsoft Edge SmartScreen이 꺼져 있습니다.", uk: "SmartScreen для Microsoft Edge вимкнено.", id: "SmartScreen untuk Microsoft Edge nonaktif.")
    } else if pua_enabled == Some(false) {
        t!("Блокировка нежелательных приложений выключена.", "Potentially unwanted app blocking is off.", ja: "PUA ブロックがオフです。", pt: "Bloqueio de apps indesejados desativado.", zh: "潜在不需要的应用阻止已关闭。", es: "Bloqueo de apps no deseadas desactivado.", de: "PUA-Blockierung ist aus.", fr: "Blocage des apps indésirables désactivé.", tr: "PUA engelleme kapalı.", tw: "PUA 封鎖已關閉。", ko: "PUA 차단이 꺼져 있습니다.", uk: "Блокування потенційно небажаних програм вимкнено.", id: "Pemblokiran aplikasi yang mungkin tidak diinginkan nonaktif.")
    } else {
        t!("Действия не требуются.", "No action needed.", ja: "対応は不要です。", pt: "Nenhuma ação necessária.", zh: "无需操作。", es: "No se requiere ninguna acción.", de: "Keine Aktion erforderlich.", fr: "Aucune action requise.", tr: "İşlem gerekmiyor.", tw: "不需要執行任何動作。", ko: "필요한 작업이 없습니다.", uk: "Дії не потрібні.", id: "Tidak perlu tindakan.")
    };
    let hvci_restart = hvci_needs_restart(hvci_on(), hvci_running());
    let sec_boot = sys::dword(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\SecureBoot\State", "UEFISecureBootEnabled") == Some(1);
    // Memory integrity being off is no fault: old graphics and sound drivers do not load with it
    let dev_badge = if hvci_restart { Badge::Warn } else if sec_boot && hvci_on() == Some(true) { Badge::Ok } else { Badge::None };
    let dev_sub = if hvci_restart {
        t!("Требуется перезагрузка для целостности памяти.", "Restart required for Memory integrity.", ja: "メモリ整合性の変更には再起動が必要です。", pt: "Reinicialização necessária para Integridade da memória.", zh: "内存完整性更改需要重启。", es: "Se requiere reiniciar para Integridad de memoria.", de: "Neustart für Speicherintegrität erforderlich.", fr: "Redémarrage requis pour l’intégrité de la mémoire.", tr: "Bellek bütünlüğü için yeniden başlatma gerekiyor.", tw: "記憶體完整性需要重新啟動。", ko: "메모리 무결성을 위해 다시 시작이 필요합니다.", uk: "Для цілісності пам'яті потрібне перезавантаження.", id: "Integritas memori perlu mulai ulang.")
    } else {
        t!("Состояние и параметры аппаратной защиты.", "View status and hardware security.", ja: "ハードウェア セキュリティの状態を表示・管理します。", pt: "Ver status e segurança de hardware.", zh: "查看和管理硬件安全功能。", es: "Ver estado y seguridad de hardware.", de: "Hardware-Sicherheitsfunktionen verwalten.", fr: "Afficher et gérer la sécurité matérielle.", tr: "Donanım güvenliği özelliklerini yönetin.", tw: "檢視與管理硬體安全性功能。", ko: "하드웨어 보안 상태를 확인하고 관리합니다.", uk: "Стан і параметри апаратного захисту.", id: "Lihat status dan keamanan perangkat keras.")
    };
    let noticed = notices::summary();
    let log = history::LOG.lock().unwrap();
    let (hist_badge, hist_sub) = match log.as_ref() {
        Some(Log::List(list)) => {
            let n = history::recent(list, &winy_common::notices::day(LATELY));
            (if n > 0 { Badge::Warn } else if list.is_empty() { Badge::Ok } else { Badge::None }, recent_detections_text(n))
        }
        Some(Log::Failed) => (Badge::None, t!("Не удалось прочитать.", "Could not be read.", ja: "読み取れませんでした。", pt: "Não foi possível ler.", zh: "无法读取。", es: "No se pudo leer.", de: "Konnte nicht gelesen werden.", fr: "Lecture impossible.", tr: "Okunamadı.", tw: "無法讀取。", ko: "읽을 수 없습니다.", uk: "Не вдалося прочитати.", id: "Tidak bisa dibaca.").into()),
        None => (Badge::None, t!("Просмотр последних действий и рекомендаций.", "View latest protection actions.", ja: "最新の保護操作と推奨事項を表示します。", pt: "Ver as ações de proteção mais recentes.", zh: "查看最新的保护操作。", es: "Ver las últimas acciones de protección.", de: "Letzte Schutzaktionen anzeigen.", fr: "Voir les dernières actions de protection.", tr: "Son koruma işlemlerini görüntüle.", tw: "檢視最新的防護動作。", ko: "최신 보호 작업을 확인합니다.", uk: "Перегляд останніх дій і рекомендацій.", id: "Lihat tindakan perlindungan terbaru.").to_string()),
    };
    let ok_sub = t!("Действия не требуются.", "No action needed.", ja: "対応は不要です。", pt: "Nenhuma ação necessária.", zh: "无需操作。", es: "No se requiere ninguna acción.", de: "Keine Aktion erforderlich.", fr: "Aucune action requise.", tr: "İşlem gerekmiyor.", tw: "不需要執行任何動作。", ko: "필요한 작업이 없습니다.", uk: "Дії не потрібні.", id: "Tidak perlu tindakan.");
    vec![
        CardInfo {
            title: t!("Защита от вирусов и угроз", "Virus & threat protection", ja: "ウイルスと脅威の防止", pt: "Proteção contra vírus e ameaças", zh: "病毒和威胁防护", es: "Protección contra virus y amenazas", de: "Viren- & Bedrohungsschutz", fr: "Protection contre les virus et menaces", tr: "Virüs ve tehdit koruması", tw: "病毒與威脅防護", ko: "바이러스 및 위협 방지", uk: "Захист від вірусів і загроз", id: "Perlindungan virus & ancaman").into(),
            sub: if av_ok { ok_sub } else { t!("Защита требует внимания.", "Action needed.", ja: "対応が必要です。", pt: "Ação necessária.", zh: "需要操作。", es: "Se requiere una acción.", de: "Aktion erforderlich.", fr: "Action requise.", tr: "İşlem gerekiyor.", tw: "需要執行動作。", ko: "조치가 필요합니다.", uk: "Захист потребує уваги.", id: "Perlu tindakan.") }.into(),
            badge: if av_ok { Badge::Ok } else { Badge::Warn },
            target: CardTarget::View(SecView::Threats),
        },
        CardInfo {
            title: t!("Защита учётных записей", "Account protection", ja: "アカウントの保護", pt: "Proteção de conta", zh: "帐户保护", es: "Protección de cuentas", de: "Kontoschutz", fr: "Protection du compte", tr: "Hesap koruması", tw: "帳戶保護", ko: "계정 보호", uk: "Захист облікових записів", id: "Perlindungan akun").into(),
            sub: t!("Управление входом и защитой учётной записи.", "Manage sign-in and account security.", ja: "サインインとアカウントのセキュリティを管理します。", pt: "Gerencie o login e a segurança da conta.", zh: "管理登录和帐户安全。", es: "Administra el inicio de sesión y la cuenta.", de: "Anmeldung und Kontosicherheit verwalten.", fr: "Gérez la connexion et la sécurité du compte.", tr: "Oturum açma ve hesap güvenliğini yönetin.", tw: "管理登入與帳戶安全性。", ko: "로그인 및 계정 보안을 관리합니다.", uk: "Керування входом і безпекою облікового запису.", id: "Atur keamanan akun dan cara masuk.").into(),
            badge: Badge::None,
            target: CardTarget::Uri("windowsdefender://account/"),
        },
        CardInfo {
            title: t!("Брандмауэр и защита сети", "Firewall & network protection", ja: "ファイアウォールとネットワーク保護", pt: "Firewall e proteção de rede", zh: "防火墙和网络保护", es: "Firewall y protección de red", de: "Firewall & Netzwerkschutz", fr: "Pare-feu et protection réseau", tr: "Güvenlik duvarı ve ağ koruması", tw: "防火牆與網路防護", ko: "방화벽 및 네트워크 보호", uk: "Брандмауер і захист мережі", id: "Firewall & perlindungan jaringan").into(),
            sub: if fw_ok { ok_sub } else { t!("Один или несколько профилей выключены.", "One or more profiles are off.", ja: "1 つ以上のプロファイルがオフです。", pt: "Um ou mais perfis estão desativados.", zh: "一个或多个配置文件已关闭。", es: "Uno o más perfiles están desactivados.", de: "Ein oder mehrere Profile sind aus.", fr: "Un ou plusieurs profils sont désactivés.", tr: "Bir veya daha fazla profil kapalı.", tw: "有一或多個設定檔已關閉。", ko: "하나 이상의 프로필이 꺼져 있습니다.", uk: "Один або кілька профілів вимкнено.", id: "Satu profil atau lebih nonaktif.") }.into(),
            badge: if fw_ok { Badge::Ok } else { Badge::Warn },
            target: CardTarget::View(SecView::Firewall),
        },
        CardInfo {
            title: t!("Управление приложениями и браузером", "App & browser control", ja: "アプリとブラウザー コントロール", pt: "Controle de aplicativos e navegador", zh: "应用和浏览器控制", es: "Control de aplicaciones y navegador", de: "App- & Browsersteuerung", fr: "Contrôle des applications et du navigateur", tr: "Uygulama ve tarayıcı denetimi", tw: "應用程式與瀏覽器控制", ko: "앱 및 브라우저 컨트롤", uk: "Керування програмами та браузером", id: "Kontrol aplikasi & browser").into(),
            sub: app_sub.into(),
            badge: if app_ok { Badge::Ok } else { Badge::Warn },
            target: CardTarget::View(SecView::AppBrowser),
        },
        CardInfo {
            title: t!("Безопасность устройства", "Device security", ja: "デバイス セキュリティ", pt: "Segurança do dispositivo", zh: "设备安全性", es: "Seguridad del dispositivo", de: "Gerätesicherheit", fr: "Sécurité de l’appareil", tr: "Cihaz güvenliği", tw: "裝置安全性", ko: "장치 보안", uk: "Безпека пристрою", id: "Keamanan perangkat").into(),
            sub: dev_sub.into(),
            badge: dev_badge,
            target: CardTarget::View(SecView::Device),
        },
        CardInfo {
            title: t!("Производительность и работоспособность", "Device performance & health", ja: "デバイスのパフォーマンスと正常性", pt: "Desempenho e integridade", zh: "设备性能和运行状况", es: "Rendimiento y estado del dispositivo", de: "Geräteleistung & -integrität", fr: "Performances et intégrité", tr: "Cihaz performansı ve sağlığı", tw: "裝置效能與健康情況", ko: "장치 성능 및 상태", uk: "Продуктивність і працездатність", id: "Kinerja & kesehatan perangkat").into(),
            sub: t!("Проверка состояния устройства и обновлений.", "Check device health and updates.", ja: "デバイスの状態と更新プログラムを確認します。", pt: "Verifique a integridade e atualizações.", zh: "检查设备运行状况和更新。", es: "Comprueba el estado y las actualizaciones.", de: "Gerätezustand und Updates prüfen.", fr: "Vérifiez l’état et les mises à jour.", tr: "Cihaz sağlığını ve güncellemeleri kontrol edin.", tw: "檢查裝置健康情況與更新。", ko: "장치 상태 및 업데이트를 확인합니다.", uk: "Перевірка стану пристрою й оновлень.", id: "Periksa kesehatan dan pembaruan perangkat.").into(),
            badge: Badge::None,
            target: CardTarget::Uri("windowsdefender://perfhealth/"),
        },
        CardInfo {
            title: t!("Параметры семьи", "Family options", ja: "ファミリーのオプション", pt: "Opções da família", zh: "家庭选项", es: "Opciones de familia", de: "Familienoptionen", fr: "Options de famille", tr: "Aile seçenekleri", tw: "家庭選項", ko: "가족 옵션", uk: "Параметри сім'ї", id: "Opsi keluarga").into(),
            sub: t!("Настройка использования устройств семьёй.", "Manage how your family uses devices.", ja: "家族のデバイス利用を管理します。", pt: "Gerencie o uso dos dispositivos da família.", zh: "管理家庭使用设备的方式。", es: "Administra el uso de dispositivos en familia.", de: "Gerätenutzung der Familie verwalten.", fr: "Gérez l’utilisation familiale des appareils.", tr: "Ailenizin cihaz kullanımını yönetin.", tw: "管理家人使用裝置的方式。", ko: "가족의 장치 사용을 관리합니다.", uk: "Налаштування використання пристроїв родиною.", id: "Atur cara keluarga memakai perangkat.").into(),
            badge: Badge::None,
            target: CardTarget::Uri("windowsdefender://family/"),
        },
        CardInfo {
            title: t!("Журнал защиты", "Protection history", ja: "保護の履歴", pt: "Histórico de proteção", zh: "保护历史记录", es: "Historial de protección", de: "Schutzverlauf", fr: "Historique de protection", tr: "Koruma geçmişi", tw: "保護歷程記錄", ko: "보호 기록", uk: "Журнал захисту", id: "Riwayat perlindungan").into(),
            sub: hist_sub,
            badge: hist_badge,
            target: CardTarget::View(SecView::History),
        },
        CardInfo {
            title: title_of(SecView::Sensors),
            sub: sensors::summary(),
            badge: Badge::None, // the list cannot promise that all is well
            target: CardTarget::View(SecView::Sensors),
        },
        CardInfo {
            title: title_of(SecView::Autoruns),
            sub: autoruns::summary(),
            badge: Badge::None,
            target: CardTarget::View(SecView::Autoruns),
        },
        CardInfo {
            title: title_of(SecView::Shield),
            sub: shield::summary(),
            badge: if shield::all_on() { Badge::Ok } else { Badge::None }, // a choice, no fault
            target: CardTarget::View(SecView::Shield),
        },
        CardInfo {
            title: notices::title(),
            sub: noticed.0,
            badge: if noticed.1 { Badge::Warn } else { Badge::None },
            target: CardTarget::View(SecView::Notices),
        },
        CardInfo {
            title: contacts::title(),
            sub: contacts::summary(),
            badge: Badge::None,
            target: CardTarget::View(SecView::Contacts),
        },
        CardInfo {
            title: lend::title(),
            sub: lend::summary(),
            badge: Badge::None,
            target: CardTarget::View(SecView::Lend),
        },
    ]
}

pub(super) const CARD_TOP: i32 = HEAD + 20;
pub(super) const CARD_H: i32 = 176;
pub(super) const CARDS_N: usize = 14;
pub(super) const CARD_GAP: i32 = 14;

#[cfg(test)]
#[test]
fn every_card_is_shown_once_and_lending_in_the_first_row() {
    let mut all = ORDER;
    all.sort_unstable();
    assert!(all.into_iter().eq(0..CARDS_N));
    assert!(ORDER[..2].contains(&13), "the narrowest window has two columns");
}

pub(super) fn grid_cols(area_logical: i32) -> usize {
    match area_logical {
        ..460 => 2,
        460..820 => 3,
        _ => 4,
    }
}

/// Card `idx` for a view scrolled by `scroll` (device px).
pub(super) fn card_rect(idx: usize, cw: i32, dpi: i32, scroll: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    let (start_x, end) = col(cw, dpi);
    let area_w = end - start_x;
    let cols = grid_cols(area_w * 96 / dpi.max(1));
    let gap = p(CARD_GAP);
    let card_w = (area_w - gap * (cols as i32 - 1)) / cols as i32;
    let card_h = p(CARD_H);
    let top0 = p(CARD_TOP) - scroll;
    let (c, row) = ((idx % cols) as i32, (idx / cols) as i32);
    let left = start_x + c * (card_w + gap);
    let top = top0 + row * (card_h + gap);
    RECT { left, top, right: left + card_w, bottom: top + card_h }
}

pub(crate) fn home_max_scroll(cw: i32, ch: i32, dpi: i32) -> i32 {
    let ch_l = ch * 96 / dpi.max(1);
    let (l, r) = col(cw, dpi);
    let cols = grid_cols((r - l) * 96 / dpi.max(1));
    let rows_n = CARDS_N.div_ceil(cols) as i32;
    let content_h = CARD_TOP + rows_n * CARD_H + (rows_n - 1) * CARD_GAP + 28;
    (content_h - ch_l).max(0)
}

pub(crate) fn card_at(cw: i32, dpi: i32, scroll: i32, x: i32, y: i32) -> Option<usize> {
    if y < HEAD * dpi / 96 {
        return None;
    }
    (0..CARDS_N).find(|&i| {
        let r = card_rect(i, cw, dpi, scroll * dpi / 96);
        x >= r.left && x < r.right && y >= r.top && y < r.bottom
    })
}

pub(crate) fn click_card(hwnd: HWND, idx: usize) -> bool {
    let list = shown_cards();
    let Some((_, c)) = list.get(idx) else { return false };
    match c.target {
        CardTarget::View(v) => {
            VIEW.set(v);
            true
        }
        CardTarget::Uri(uri) => {
            open_uri(hwnd, uri);
            false
        }
    }
}

#[cfg(test)]
mod glance_tests {
    use super::*;

    #[test]
    fn a_fault_weighs_more_than_news() {
        assert_eq!([glance(false, 0), glance(false, 2), glance(true, 0), glance(true, 2)], [Glance::Good, Glance::Look(2), Glance::Bad, Glance::Bad]);
    }
}
