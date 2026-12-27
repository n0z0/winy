//! Lending the PC (`common::lend`): a mark in the tray, there once the office folders are named in Settings. A click looks at the
//! office files once more and changes to the account for lending. When something could still be read the PC is not handed over, and
//! the bar says so. The work itself is `Winy.exe lend enter`.
use super::*;
use std::os::windows::process::CommandExt;

pub(crate) const KEY: &str = "winy-lend";
const UID: u32 = 0x5e07;
const SHOWN_MS: u32 = 12_000;
/// A browser was told not to give an office document to a page (office_check.rs).
pub(crate) const REFUSED: u32 = 1;

static BUSY: AtomicBool = AtomicBool::new(false);
/// What went wrong, for `done`.
static WHY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn name() -> &'static str {
    t!("Одолжить компьютер", "Lend this PC", ja: "この PC を貸す", pt: "Emprestar este PC", zh: "借出这台电脑", es: "Prestar este PC", de: "Diesen PC verleihen", fr: "Prêter ce PC", tr: "Bu bilgisayarı ödünç ver", tw: "借出這台電腦", ko: "이 PC 빌려주기", uk: "Позичити комп’ютер", id: "Pinjamkan laptop ini")
}

fn tip() -> String {
    let about = t!("Рабочие документы будут закрыты для другого человека", "The other person cannot open your office documents", ja: "相手は業務文書を開けません", pt: "A outra pessoa não consegue abrir seus documentos do trabalho", zh: "对方无法打开您的办公文档", es: "La otra persona no puede abrir tus documentos de trabajo", de: "Die andere Person kann Ihre Arbeitsdokumente nicht öffnen", fr: "L’autre personne ne peut pas ouvrir vos documents de travail", tr: "Diğer kişi iş belgelerinizi açamaz", tw: "對方無法開啟您的辦公文件", ko: "다른 사람은 업무 문서를 열 수 없습니다", uk: "Інша людина не зможе відкрити ваші робочі документи", id: "Peminjam tidak bisa membuka dokumen kantor Anda");
    format!("{}\n{about}", name())
}

/// Teal, with a person.
unsafe fn icon() -> HICON {
    sensors::icon_of(|x, y| {
        let head = x * x + (y + 3.6) * (y + 3.6) <= 9.6;
        let body = (1.2..=7.0).contains(&y) && x * x / 36.0 + (y - 7.0) * (y - 7.0) / 33.0 <= 1.0;
        (if head || body { [255, 255, 255] } else { [15, 118, 110] }, (12.0 - (x * x + y * y).sqrt()).clamp(0.0, 1.0))
    })
}

/// Puts the mark up or takes it away, after a change in Settings too.
pub(crate) unsafe fn sync(bar: HWND) {
    office_check::follow(bar);
    let set_up = !winy_common::lend::folders().is_empty();
    TAPPS.with_borrow_mut(|t| {
        if let Some(i) = t.iter().position(|x| x.key == KEY) {
            DestroyIcon(t.remove(i).icon);
        }
        if set_up {
            let pid = std::process::id();
            t.push(TIcon { hwnd: bar, uid: UID, guid: [0; 16], pid, icon: icon(), cb: LEND, ver: 0, hidden: false, standard_tip: false, tip: tip(), key: KEY.into(), overflow_key: KEY.into() });
        }
    });
    repaint_if_changed(bar, false);
}

unsafe fn say(bar: HWND, text: String) {
    KillTimer(bar, 2);
    if show_tip(text, tip_cx(&bar_layout(bar), CLOCK), false) {
        SetTimer(bar, 6, SHOWN_MS, None); // timer 6 hides the tip
    }
}

/// LEND: a click on the mark (`lp` is the mouse message), 0 when the work is over, or REFUSED.
pub(crate) unsafe fn on_message(bar: HWND, ev: u32) {
    match ev {
        0 => {
            let Some(why) = WHY.lock().unwrap().take() else { return hide_tip(bar) };
            let head = t!("Компьютер не передан: рабочие документы могли остаться открытыми", "The PC was not handed over: office documents might have stayed open", ja: "PC は引き渡されませんでした。業務文書が開ける可能性があります", pt: "O PC não foi entregue: documentos do trabalho poderiam ficar abertos", zh: "电脑未借出：办公文档可能仍可打开", es: "El PC no se entregó: los documentos de trabajo podrían quedar abiertos", de: "Der PC wurde nicht übergeben: Arbeitsdokumente könnten offen geblieben sein", fr: "Le PC n’a pas été prêté : des documents de travail pourraient rester ouverts", tr: "Bilgisayar verilmedi: iş belgeleri açık kalabilirdi", tw: "電腦未借出：辦公文件可能仍可開啟", ko: "PC를 넘기지 않았습니다. 업무 문서가 열려 있을 수 있습니다", uk: "Комп’ютер не передано: робочі документи могли лишитися відкритими", id: "Laptop belum dipinjamkan: dokumen kantor mungkin masih bisa dibuka");
            say(bar, format!("{head}\n{why}"));
        }
        REFUSED => {
            if let Some(text) = office_check::said() {
                say(bar, text);
            }
        }
        WM_LBUTTONUP if !BUSY.swap(true, Relaxed) => {
            say(bar, t!("Проверяю рабочие документы…", "Checking the office documents…", ja: "業務文書を確認しています…", pt: "Verificando os documentos do trabalho…", zh: "正在检查办公文档…", es: "Comprobando los documentos de trabajo…", de: "Arbeitsdokumente werden geprüft…", fr: "Vérification des documents de travail…", tr: "İş belgeleri denetleniyor…", tw: "正在檢查辦公文件…", ko: "업무 문서를 확인하는 중…", uk: "Перевіряю робочі документи…", id: "Memeriksa dokumen kantor…").into());
            let bar = bar as isize;
            std::thread::spawn(move || {
                *WHY.lock().unwrap() = enter().err();
                BUSY.store(false, Relaxed);
                unsafe { PostMessageW(bar as HWND, LEND, 0, 0) };
            });
        }
        WM_RBUTTONUP => {
            winy_common::settings::open_lend();
        }
        _ => {}
    }
}

/// The bar runs with administrator rights, so nothing asks.
fn enter() -> Result<(), String> {
    let exe = winy_common::install::self_exe();
    let o = Command::new(&exe).args(["lend", "enter"]).creation_flags(NO_WINDOW).output().map_err(|e| format!("{}: {e}", exe.display()))?;
    if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stdout).trim().to_string()) }
}
