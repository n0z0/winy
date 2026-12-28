//! Asked once on the desktop, for those who got Winy by updates and never saw the installer's question: is this PC lent sometimes?
//! It opens the page of Winy Settings where the office folders are named, and changes nothing by itself.
//! The same window says once that updates do not get through, why, and opens the page of the updates.
use super::card::{Card, Icon, Part, W};
use super::popup::popup_window;
use crate::*;
use winy_common::install::{Cause, cause_named, why};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

const TIMER_DISMISS: usize = 1;
const STAY: u32 = 120_000;
/// Nobody has touched the PC for this long: nobody would see it.
const AWAY_MS: u32 = 60_000;

thread_local! {
    static SHOWN: Cell<(f32, Option<Part>)> = const { Cell::new((1.0, None)) }; // the scale, and what the pointer is on
    static STUCK: Cell<Option<Cause>> = const { Cell::new(None) }; // None: the question about lending
}

fn stuck(c: Cause) -> Card {
    Card {
        icon: Icon::Bad,
        title: t!("Winy не удаётся обновиться", "Winy cannot update itself", ja: "Winy を更新できません", pt: "A Winy não consegue se atualizar", zh: "Winy 无法更新", es: "Winy no puede actualizarse", de: "Winy kann sich nicht aktualisieren", fr: "Winy n’arrive pas à se mettre à jour", tr: "Winy güncellenemiyor", tw: "Winy 無法更新", ko: "Winy를 업데이트할 수 없습니다", uk: "Winy не вдається оновитися", id: "Winy belum bisa diperbarui").into(),
        body: if c == Cause::Unknown {
            t!("Уже сутки обновление не проходит. Winy работает в прежней версии и пробует каждый час.", "No update has got through for a day. Winy keeps working in its present version and tries every hour.", ja: "1 日間更新できていません。Winy は今のバージョンのまま動作し、1 時間ごとに再試行します。", pt: "Nenhuma atualização passou há um dia. A Winy continua na versão atual e tenta a cada hora.", zh: "已有一天无法更新。Winy 会以当前版本继续工作，并每小时重试。", es: "Lleva un día sin poder actualizarse. Winy sigue en su versión actual y lo intenta cada hora.", de: "Seit einem Tag kommt kein Update durch. Winy läuft in der jetzigen Version weiter und versucht es stündlich.", fr: "Aucune mise à jour ne passe depuis un jour. Winy continue dans sa version actuelle et réessaie chaque heure.", tr: "Bir gündür güncelleme yapılamıyor. Winy şimdiki sürümüyle çalışmayı sürdürüyor ve her saat deniyor.", tw: "已有一天無法更新。Winy 會以目前版本繼續運作，並每小時重試。", ko: "하루 동안 업데이트하지 못했습니다. Winy는 현재 버전으로 계속 작동하며 매시간 다시 시도합니다.", uk: "Уже добу оновлення не проходить. Winy працює в поточній версії та пробує щогодини.", id: "Sudah sehari pembaruan tidak berhasil. Winy tetap berjalan dengan versi sekarang dan mencoba lagi tiap jam.").into()
        } else {
            why(c).into()
        },
        link: false,
        left: t!("Закрыть", "Close", ja: "閉じる", pt: "Fechar", zh: "关闭", es: "Cerrar", de: "Schließen", fr: "Fermer", tr: "Kapat", tw: "關閉", ko: "닫기", uk: "Закрити", id: "Tutup"),
        right: t!("Обновления", "See updates", ja: "更新を見る", pt: "Atualizações", zh: "查看更新", es: "Ver", de: "Updates", fr: "Mises à jour", tr: "Güncellemeler", tw: "查看更新", ko: "업데이트 보기", uk: "Оновлення", id: "Lihat"),
    }
}

fn card() -> Card {
    if let Some(c) = STUCK.get() {
        return stuck(c);
    }
    Card {
        icon: Icon::Person,
        title: t!("Даёте этот компьютер другим?", "Do you lend this PC sometimes?", ja: "この PC を人に貸しますか？", pt: "Você empresta este PC?", zh: "您会把电脑借给别人吗？", es: "¿Prestas este PC a veces?", de: "Verleihen Sie diesen PC?", fr: "Prêtez-vous parfois ce PC ?", tr: "Bu bilgisayarı ödünç verir misiniz?", tw: "您會把電腦借給別人嗎？", ko: "이 PC를 빌려주기도 하나요?", uk: "Позичаєте цей комп’ютер?", id: "Laptop ini kadang dipinjam?").into(),
        body: t!("Выберите рабочую папку. Другой человек не сможет её открыть, для вас ничего не изменится.", "Choose your office folder. The other person will not be able to open it, and nothing changes for you.", ja: "業務フォルダーを選んでください。相手はそのフォルダーを開けません。あなたの使い方は変わりません。", pt: "Escolha a pasta do trabalho. A outra pessoa não poderá abri-la, e para você nada muda.", zh: "请选择办公文件夹。对方将无法打开它，您的使用不受影响。", es: "Elige tu carpeta de trabajo. La otra persona no podrá abrirla y para ti no cambia nada.", de: "Wählen Sie Ihren Arbeitsordner. Die andere Person kann ihn nicht öffnen, für Sie ändert sich nichts.", fr: "Choisissez votre dossier de travail. L’autre personne ne pourra pas l’ouvrir, et rien ne change pour vous.", tr: "İş klasörünüzü seçin. Diğer kişi onu açamaz, sizin için bir şey değişmez.", tw: "請選擇辦公資料夾。對方將無法開啟它，您的使用不受影響。", ko: "업무 폴더를 선택하세요. 다른 사람은 열 수 없고, 사용자에게는 달라지는 것이 없습니다.", uk: "Виберіть робочу теку. Інша людина не зможе її відкрити, для вас нічого не зміниться.", id: "Pilih folder kantor Anda. Peminjam tidak akan bisa membukanya, dan untuk Anda tidak ada yang berubah.").into(),
        link: false,
        left: t!("Не нужно", "No need", ja: "不要", pt: "Não preciso", zh: "不需要", es: "No hace falta", de: "Nicht nötig", fr: "Pas besoin", tr: "Gerek yok", tw: "不需要", ko: "필요 없음", uk: "Не потрібно", id: "Tidak perlu"),
        right: t!("Выбрать", "Choose folder", ja: "選ぶ", pt: "Escolher", zh: "选择文件夹", es: "Elegir", de: "Auswählen", fr: "Choisir", tr: "Klasör seç", tw: "選擇資料夾", ko: "폴더 선택", uk: "Вибрати", id: "Pilih folder"),
    }
}

fn hit(lp: LPARAM) -> Option<Part> {
    let (c, s) = (card(), SHOWN.get().0);
    c.hit(lp, s, unsafe { c.height(s) })
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let (s, hover) = SHOWN.get();
            card().paint(hwnd, s, hover);
        }
        WM_ERASEBKGND => return 1,
        WM_TIMER if wp == TIMER_DISMISS => {
            DestroyWindow(hwnd);
        }
        WM_MOUSEMOVE => {
            let (s, was) = SHOWN.get();
            let now = hit(lp);
            if now != was {
                SHOWN.set((s, now));
                InvalidateRect(hwnd, null(), 0);
            }
        }
        WM_LBUTTONUP => {
            let Some(part) = hit(lp) else { return 0 };
            if part == Part::Right {
                if STUCK.get().is_some() { winy_common::install::open_update_page(); } else { winy_common::settings::open_lend(); }
            }
            DestroyWindow(hwnd);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

fn away() -> bool {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe { GetLastInputInfo(&mut i) != 0 && windows_sys::Win32::System::SystemInformation::GetTickCount().wrapping_sub(i.dwTime) >= AWAY_MS }
}

/// False when nobody could see it now; then it is asked another time.
pub(super) fn ask() -> bool {
    if i18n::install::is_fullscreen_or_busy() || away() {
        return false;
    }
    let s = ui::scale();
    SHOWN.set((s, None));
    unsafe {
        popup_window("WinyOfficeQuestion", wndproc, s, W, card().height(s), |hwnd| {
            SetTimer(hwnd, TIMER_DISMISS, STAY, None);
        });
    }
    true
}

/// `--update-stuck <cause>`. False when nobody could see it now.
pub(super) fn tell_stuck(cause: &str) -> bool {
    STUCK.set(Some(cause_named(cause)));
    ask()
}
