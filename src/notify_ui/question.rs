//! Asked once on the desktop, for those who got Winy by updates and never saw the installer's question: is this PC lent sometimes?
//! It opens the page of Winy Settings where the office folders are named, and changes nothing by itself.
use super::card::{Card, Icon, Part, W};
use super::popup::popup_window;
use crate::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

const TIMER_DISMISS: usize = 1;
const STAY: u32 = 120_000;
/// Nobody has touched the PC for this long: nobody would see it.
const AWAY_MS: u32 = 60_000;

thread_local! {
    static SHOWN: Cell<(f32, Option<Part>)> = const { Cell::new((1.0, None)) }; // the scale, and what the pointer is on
}

fn card() -> Card {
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
                winy_common::settings::open_lend();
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
