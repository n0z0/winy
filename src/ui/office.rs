//! The one question after an installation: where the office documents are. A click on a folder sets up lending the PC (`install::lend`);
//! "none here" is an answer too. It is asked once, everything else about it stands in Settings.
use super::*;
use crate::install::lend;

const ID_FOLDER: usize = 30; // + its place in the list, at most 4
const ID_OTHER: usize = 34;
const ID_NONE: usize = 35;
const ID_READY: usize = 36;

enum Card {
    Question(Option<String>), // why the last answer did not work
    Working,
    Ready,
}

thread_local! {
    static CARD: std::cell::RefCell<Option<(Card, Vec<String>)>> = const { std::cell::RefCell::new(None) };
}
/// How setting it up ended, for `done`.
static ENDED: Mutex<Option<Result<String, String>>> = Mutex::new(None);

pub(crate) fn open() -> bool {
    CARD.with_borrow(|c| c.is_some())
}

/// After a job: only when something was installed, and only until it has been answered.
pub(crate) fn offer() {
    let installed = RESULTS.lock().unwrap().iter().any(|(_, install, err)| *install && err.is_none());
    if installed && !lend::asked() {
        CARD.set(Some((Card::Question(None), i18n::lend::suggestions())));
    }
}

fn card_box() -> Box4 {
    let rows = CARD.with_borrow(|c| c.as_ref().map_or(0, |c| if matches!(c.0, Card::Question(_)) { c.1.len() + 1 } else { 0 }));
    panel_boxes(WIN_W, 190.0 + rows as f32 * 44.0).0
}

fn row_box(i: usize) -> Box4 {
    let d = card_box();
    let t = d[1] + 106.0 + i as f32 * 44.0;
    [d[0] + 24.0, t, d[2] - 24.0, t + 38.0]
}

fn end_box(wide: bool) -> Box4 {
    let d = card_box();
    [d[2] - 24.0 - if wide { 330.0 } else { BTN_W }, d[3] - 20.0 - BTN_H, d[2] - 24.0, d[3] - 20.0]
}

pub(crate) fn hit(inside: impl Fn(Box4) -> bool) -> Option<usize> {
    CARD.with_borrow(|c| {
        let (card, folders) = c.as_ref()?;
        match card {
            Card::Working => None,
            Card::Ready => inside(end_box(false)).then_some(ID_READY),
            Card::Question(_) if inside(end_box(true)) => Some(ID_NONE),
            Card::Question(_) => (0..=folders.len()).find(|&i| inside(row_box(i))).map(|i| if i < folders.len() { ID_FOLDER + i } else { ID_OTHER }),
        }
    })
}

pub(crate) unsafe fn click(hwnd: HWND, id: usize) {
    match id {
        ID_READY => CARD.set(None),
        ID_NONE => {
            lend::answered();
            CARD.set(None);
        }
        ID_OTHER => {
            if let Some(f) = i18n::files::pick_folder(hwnd) {
                set_up(hwnd, f);
            }
        }
        _ => {
            if let Some(f) = CARD.with_borrow(|c| c.as_ref()?.1.get(id.wrapping_sub(ID_FOLDER)).cloned()) {
                set_up(hwnd, f);
            }
        }
    }
    HOVER.set(None);
    InvalidateRect(hwnd, null(), 0);
}

/// Every file in the folder gets an entry, which takes a while in a big one: off the UI thread.
fn set_up(hwnd: HWND, folder: String) {
    CARD.with_borrow_mut(|c| if let Some(c) = c { c.0 = Card::Working });
    BUSY.store(true, Relaxed);
    let h = hwnd as isize;
    thread::spawn(move || {
        *ENDED.lock().unwrap() = Some(lend::on(&[&folder]));
        BUSY.store(false, Relaxed);
        i18n::notices::tell(); // the bar shows its mark
        unsafe { PostMessageW(h as HWND, WM_LEND_DONE, 0, 0) };
    });
}

pub(crate) unsafe fn done(hwnd: HWND) {
    let Some(r) = ENDED.lock().unwrap().take() else { return };
    if r.is_ok() {
        lend::answered();
    }
    CARD.with_borrow_mut(|c| if let Some(c) = c { c.0 = match r { Ok(_) => Card::Ready, Err(e) => Card::Question(Some(e)) } });
    InvalidateRect(hwnd, null(), 0);
}

pub(crate) unsafe fn paint(ui: &Ui, hover: Option<usize>) {
    CARD.with_borrow(|c| {
        let Some((card, folders)) = c else { return };
        let hot = |id: usize| hover == Some(id);
        ui.shape([0.0, 0.0, WIN_W, WIN_H + 1.0], 0.0, argb(0, 160));
        let d = card_box();
        ui.round(d, 4.0, PANEL, BORDER);
        ui.shape([d[0], d[1], d[2], d[1] + 3.0], 0.0, argb(ACCENT, 255));
        let line = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;
        let about = |s: &str, color: u32| ui.text(s, [d[0] + 24.0, d[1] + 54.0, d[2] - 24.0, d[1] + 98.0], 12.5, 400, color, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS);
        let title = |s: &str| ui.text(s, [d[0] + 24.0, d[1] + 20.0, d[2] - 24.0, d[1] + 48.0], 16.0, 600, TEXT, line);
        match card {
            Card::Working => {
                title(t!("Закрываю папку…", "Closing the folder…", ja: "フォルダーを保護しています…", pt: "Fechando a pasta…", zh: "正在保护文件夹…", es: "Cerrando la carpeta…", de: "Ordner wird geschützt…", fr: "Fermeture du dossier…", tr: "Klasör kapatılıyor…", tw: "正在保護資料夾…", ko: "폴더를 보호하는 중…", uk: "Закриваю теку…", id: "Menutup folder kantor…"));
                about(t!("Сами документы не меняются.", "The documents themselves are not changed.", ja: "文書そのものは変更されません。", pt: "Os documentos em si não são alterados.", zh: "文档本身不会更改。", es: "Los documentos no cambian.", de: "Die Dokumente selbst werden nicht verändert.", fr: "Les documents eux-mêmes ne changent pas.", tr: "Belgelerin kendisi değişmez.", tw: "文件本身不會變更。", ko: "문서 자체는 바뀌지 않습니다.", uk: "Самі документи не змінюються.", id: "Isi dokumennya tidak diubah."), DIM);
            }
            Card::Ready => {
                title(t!("Готово", "Ready", ja: "準備ができました", pt: "Pronto", zh: "已就绪", es: "Listo", de: "Fertig", fr: "C’est prêt", tr: "Hazır", tw: "已就緒", ko: "준비되었습니다", uk: "Готово", id: "Sudah siap"));
                let bar = PLUGINS.iter().zip(&INSTALLED).any(|(p, on)| p.name == "topbar" && on.load(Relaxed));
                about(if bar {
                    t!("Чтобы одолжить компьютер, нажмите значок с человеком на панели Winy. Папки можно изменить в Настройки > Безопасность.", "To lend this PC, click the mark with a person on the Winy taskbar. The folders can be changed in Settings > Security.", ja: "PC を貸すときは、Winy のタスク バーの人のアイコンを押します。フォルダーは [設定] > [セキュリティ] で変更できます。", pt: "Para emprestar o PC, clique no ícone de pessoa na barra do Winy. As pastas podem ser alteradas em Configurações > Segurança.", zh: "要借出电脑，请点击 Winy 任务栏上的人形图标。可在“设置”>“安全”中更改文件夹。", es: "Para prestar el PC, haz clic en el icono de persona de la barra de Winy. Las carpetas se cambian en Configuración > Seguridad.", de: "Zum Verleihen klicken Sie auf das Personensymbol der Winy-Leiste. Die Ordner lassen sich unter Einstellungen > Sicherheit ändern.", fr: "Pour prêter le PC, cliquez sur l’icône de personne de la barre Winy. Les dossiers se changent dans Paramètres > Sécurité.", tr: "Bilgisayarı ödünç vermek için Winy çubuğundaki kişi simgesine tıklayın. Klasörler Ayarlar > Güvenlik'te değiştirilebilir.", tw: "要借出電腦，請按 Winy 工作列上的人形圖示。可在「設定」>「安全性」中變更資料夾。", ko: "PC를 빌려주려면 Winy 작업 표시줄의 사람 아이콘을 누르세요. 폴더는 설정 > 보안에서 바꿀 수 있습니다.", uk: "Щоб позичити комп’ютер, натисніть значок з людиною на панелі Winy. Теки можна змінити в Налаштування > Безпека.", id: "Untuk meminjamkan laptop, klik ikon orang di taskbar Winy. Foldernya bisa diubah di Settings > Security.")
                } else {
                    t!("Чтобы одолжить компьютер, выберите на экране входа учётную запись Pinjam. Папки можно изменить в Настройки > Безопасность.", "To lend this PC, choose the account Pinjam on the sign-in screen. The folders can be changed in Settings > Security.", ja: "PC を貸すときは、サインイン画面で Pinjam アカウントを選びます。フォルダーは [設定] > [セキュリティ] で変更できます。", pt: "Para emprestar o PC, escolha a conta Pinjam na tela de entrada. As pastas podem ser alteradas em Configurações > Segurança.", zh: "要借出电脑，请在登录屏幕上选择 Pinjam 帐户。可在“设置”>“安全”中更改文件夹。", es: "Para prestar el PC, elige la cuenta Pinjam en la pantalla de inicio. Las carpetas se cambian en Configuración > Seguridad.", de: "Zum Verleihen wählen Sie auf dem Anmeldebildschirm das Konto Pinjam. Die Ordner lassen sich unter Einstellungen > Sicherheit ändern.", fr: "Pour prêter le PC, choisissez le compte Pinjam sur l’écran de connexion. Les dossiers se changent dans Paramètres > Sécurité.", tr: "Bilgisayarı ödünç vermek için oturum açma ekranında Pinjam hesabını seçin. Klasörler Ayarlar > Güvenlik'te değiştirilebilir.", tw: "要借出電腦，請在登入畫面選擇 Pinjam 帳戶。可在「設定」>「安全性」中變更資料夾。", ko: "PC를 빌려주려면 로그인 화면에서 Pinjam 계정을 선택하세요. 폴더는 설정 > 보안에서 바꿀 수 있습니다.", uk: "Щоб позичити комп’ютер, виберіть на екрані входу обліковий запис Pinjam. Теки можна змінити в Налаштування > Безпека.", id: "Untuk meminjamkan laptop, pilih akun Pinjam di layar masuk. Foldernya bisa diubah di Settings > Security.")
                }, DIM);
                button(ui, end_box(false), t!("Понятно", "OK", ja: "OK", pt: "OK", zh: "知道了", es: "Entendido", de: "OK", fr: "OK", tr: "Tamam", tw: "知道了", ko: "확인", uk: "Зрозуміло", id: "Mengerti"), 0, hot(ID_READY));
            }
            Card::Question(why) => {
                title(t!("Где ваши рабочие документы?", "Where are your office documents?", ja: "業務文書はどこにありますか？", pt: "Onde estão seus documentos do trabalho?", zh: "您的办公文档在哪里？", es: "¿Dónde están tus documentos de trabajo?", de: "Wo liegen Ihre Arbeitsdokumente?", fr: "Où sont vos documents de travail ?", tr: "İş belgeleriniz nerede?", tw: "您的辦公文件在哪裡？", ko: "업무 문서는 어디에 있나요?", uk: "Де ваші робочі документи?", id: "Di mana dokumen kantor Anda?"));
                match why {
                    Some(e) => about(e, BAD),
                    None => about(t!("Когда вы одолжите компьютер, другой человек не сможет открыть эту папку. Для вас ничего не меняется.", "When you lend this PC, the other person cannot open this folder. Nothing changes for you.", ja: "PC を貸しても、相手はこのフォルダーを開けません。あなたの使い方は変わりません。", pt: "Quando você emprestar o PC, a outra pessoa não poderá abrir esta pasta. Para você nada muda.", zh: "借出电脑时，对方无法打开此文件夹。您的使用不受影响。", es: "Cuando prestes el PC, la otra persona no podrá abrir esta carpeta. Para ti no cambia nada.", de: "Wenn Sie den PC verleihen, kann die andere Person diesen Ordner nicht öffnen. Für Sie ändert sich nichts.", fr: "Quand vous prêtez le PC, l’autre personne ne peut pas ouvrir ce dossier. Rien ne change pour vous.", tr: "Bilgisayarı ödünç verdiğinizde diğer kişi bu klasörü açamaz. Sizin için bir şey değişmez.", tw: "借出電腦時，對方無法開啟此資料夾。您的使用不受影響。", ko: "PC를 빌려줘도 상대방은 이 폴더를 열 수 없습니다. 나에게는 바뀌는 것이 없습니다.", uk: "Коли ви позичите комп’ютер, інша людина не зможе відкрити цю теку. Для вас нічого не змінюється.", id: "Saat laptop dipinjam, orang lain tidak bisa membuka folder ini. Untuk Anda tidak ada yang berubah."), DIM),
                }
                let other = t!("Выбрать другую папку…", "Choose another folder…", ja: "別のフォルダーを選ぶ…", pt: "Escolher outra pasta…", zh: "选择其他文件夹…", es: "Elegir otra carpeta…", de: "Anderen Ordner wählen…", fr: "Choisir un autre dossier…", tr: "Başka klasör seç…", tw: "選擇其他資料夾…", ko: "다른 폴더 선택…", uk: "Вибрати іншу теку…", id: "Pilih folder lain…");
                for (i, label) in folders.iter().map(String::as_str).chain([other]).enumerate() {
                    let (b, last) = (row_box(i), i == folders.len());
                    let over = hot(if last { ID_OTHER } else { ID_FOLDER + i });
                    ui.round(b, 4.0, if over { rgb(66, 72, 80) } else { rgb(56, 56, 56) }, if over { LIT } else { BORDER });
                    ui.text(label, [b[0] + 14.0, b[1], b[2] - 14.0, b[3]], 13.5, 500, if last { DIM } else { TEXT }, line);
                }
                button(ui, end_box(true), t!("Здесь нет рабочих документов", "No office documents on this PC", ja: "この PC に業務文書はない", pt: "Não há documentos do trabalho aqui", zh: "这台电脑没有办公文档", es: "Aquí no hay documentos de trabajo", de: "Hier gibt es keine Arbeitsdokumente", fr: "Pas de documents de travail ici", tr: "Burada iş belgesi yok", tw: "這台電腦沒有辦公文件", ko: "이 PC에는 업무 문서가 없음", uk: "Тут немає робочих документів", id: "Tidak ada dokumen kantor di sini"), 1, hot(ID_NONE));
            }
        }
    });
}
