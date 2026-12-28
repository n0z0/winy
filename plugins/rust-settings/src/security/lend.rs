//! "Lend this PC": one question, where the office documents are. Winy makes the account and closes the folders to it by itself
//! (`Winy.exe lend …`, with administrator rights).
use super::*;
use crate::rows::run_elevated_hidden;
use std::sync::atomic::Ordering::Relaxed;
use winy_common::lend;

static BUSY: AtomicBool = AtomicBool::new(false);

/// What people type who look for this page.
pub(super) const WORDS: &[&str] = &[
    "mode pinjam", "pinjam laptop", "pinjamkan laptop", "meminjamkan laptop", "folder kantor", "dokumen kantor", "folder kerja", "dokumen kerja", "akun tamu", "tamu", "kantor",
    "lend this pc", "lending", "borrow", "guest account", "guest", "office folder", "office documents", "work folder", "work documents",
];

pub(super) fn title() -> String {
    t!("Одолжить компьютер", "Lend this PC", ja: "この PC を貸す", pt: "Emprestar este PC", zh: "借出这台电脑", es: "Prestar este PC", de: "Diesen PC verleihen", fr: "Prêter ce PC", tr: "Bu bilgisayarı ödünç ver", tw: "借出這台電腦", ko: "이 PC 빌려주기", uk: "Позичити комп’ютер", id: "Pinjamkan laptop ini").into()
}

pub(super) fn about() -> String {
    t!("Другой человек пользуется компьютером, но не может открыть ваши рабочие документы.", "Somebody else uses the PC and cannot open your office documents.", ja: "ほかの人が PC を使っても、業務文書は開けません。", pt: "Outra pessoa usa o PC e não consegue abrir seus documentos do trabalho.", zh: "他人可以使用电脑，但无法打开您的办公文档。", es: "Otra persona usa el PC y no puede abrir tus documentos de trabajo.", de: "Jemand anderes nutzt den PC und kann Ihre Arbeitsdokumente nicht öffnen.", fr: "Une autre personne utilise le PC sans pouvoir ouvrir vos documents de travail.", tr: "Başkası bilgisayarı kullanır ama iş belgelerinizi açamaz.", tw: "他人可以使用電腦，但無法開啟您的辦公文件。", ko: "다른 사람이 PC를 써도 업무 문서는 열 수 없습니다.", uk: "Інша людина користується комп’ютером, але не може відкрити ваші робочі документи.", id: "Orang lain bisa memakai laptop, tetapi tidak bisa membuka dokumen kantor Anda.").into()
}

pub(super) fn summary() -> String {
    match lend::folders().len() {
        0 => about(),
        n => tf!("Закрытых рабочих папок: {n}.", "Office folders closed: {n}.", ja: "保護中の業務フォルダー: {n}", pt: "Pastas do trabalho fechadas: {n}.", zh: "已保护的办公文件夹：{n}。", es: "Carpetas de trabajo cerradas: {n}.", de: "Geschützte Arbeitsordner: {n}.", fr: "Dossiers de travail fermés : {n}.", tr: "Kapalı iş klasörü: {n}.", tw: "已保護的辦公資料夾：{n}。", ko: "보호된 업무 폴더: {n}.", uk: "Закритих робочих тек: {n}.", id: "Folder kantor yang ditutup: {n}."),
    }
}

fn pick() -> Row {
    Row::Item(t!("Выбрать другую папку…", "Choose another folder…", ja: "別のフォルダーを選ぶ…", pt: "Escolher outra pasta…", zh: "选择其他文件夹…", es: "Elegir otra carpeta…", de: "Anderen Ordner wählen…", fr: "Choisir un autre dossier…", tr: "Başka klasör seç…", tw: "選擇其他資料夾…", ko: "다른 폴더 선택…", uk: "Вибрати іншу теку…", id: "Pilih folder lain…").into(), String::new(), Cmd::LendPick)
}

pub(super) fn rows() -> Vec<Row> {
    let mine = lend::folders();
    let mut out = vec![];
    if BUSY.load(Relaxed) {
        out.push(Row::Info(t!("Закрываю папки…", "Closing the folders…", ja: "フォルダーを保護しています…", pt: "Fechando as pastas…", zh: "正在保护文件夹…", es: "Cerrando las carpetas…", de: "Ordner werden geschützt…", fr: "Fermeture des dossiers…", tr: "Klasörler kapatılıyor…", tw: "正在保護資料夾…", ko: "폴더를 보호하는 중…", uk: "Закриваю теки…", id: "Menutup folder kantor…").into(), String::new()));
    } else if let Some(why) = lend::failure() {
        out.push(Row::State(t!("Не получилось", "That did not work", ja: "できませんでした", pt: "Não funcionou", zh: "未成功", es: "No funcionó", de: "Das hat nicht geklappt", fr: "Cela n’a pas marché", tr: "Olmadı", tw: "未成功", ko: "실패했습니다", uk: "Не вдалося", id: "Tidak berhasil").into(), why, Tone::Todo));
    }
    out.push(Row::Header(t!("Где ваши рабочие документы?", "Where are your office documents?", ja: "業務文書はどこにありますか？", pt: "Onde estão seus documentos do trabalho?", zh: "您的办公文档在哪里？", es: "¿Dónde están tus documentos de trabajo?", de: "Wo liegen Ihre Arbeitsdokumente?", fr: "Où sont vos documents de travail ?", tr: "İş belgeleriniz nerede?", tw: "您的辦公文件在哪裡？", ko: "업무 문서는 어디에 있나요?", uk: "Де ваші робочі документи?", id: "Di mana dokumen kantor Anda?").into()));
    for f in &mine {
        out.push(Row::Item(f.clone(), t!("Убрать", "Remove", ja: "削除", pt: "Remover", zh: "移除", es: "Quitar", de: "Entfernen", fr: "Retirer", tr: "Kaldır", tw: "移除", ko: "제거", uk: "Прибрати", id: "Keluarkan").into(), Cmd::LendRemove(f.clone())));
    }
    for f in lend::suggestions().into_iter().filter(|s| !mine.iter().any(|m| m.eq_ignore_ascii_case(s))) {
        out.push(Row::Item(f.clone(), t!("Это она", "Use this one", ja: "これを使う", pt: "Usar esta", zh: "使用此文件夹", es: "Usar esta", de: "Diesen nehmen", fr: "Utiliser celui-ci", tr: "Bunu kullan", tw: "使用此資料夾", ko: "이 폴더 사용", uk: "Це вона", id: "Pakai yang ini").into(), Cmd::LendAdd(f)));
    }
    out.push(pick());
    if mine.is_empty() {
        return out;
    }
    out.extend(sites());
    out.push(Row::Header(t!("Как одолжить", "How to lend it", ja: "貸し方", pt: "Como emprestar", zh: "如何借出", es: "Cómo prestarlo", de: "So verleihen Sie ihn", fr: "Comment le prêter", tr: "Nasıl ödünç verilir", tw: "如何借出", ko: "빌려주는 방법", uk: "Як позичити", id: "Cara meminjamkan").into()));
    out.push(Row::Info(if crate::rows::topbar_installed() {
        t!("Нажмите значок с человеком на панели Winy, затем выберите «{n}»", "Click the mark with a person on the Winy taskbar, then choose \"{n}\"", ja: "Winy のタスク バーの人のアイコンを押し、「{n}」を選びます", pt: "Clique no ícone de pessoa na barra do Winy e escolha \"{n}\"", zh: "点击 Winy 任务栏上的人形图标，然后选择“{n}”", es: "Haz clic en el icono de persona de la barra de Winy y elige «{n}»", de: "Klicken Sie auf das Personensymbol der Winy-Leiste und wählen Sie „{n}“", fr: "Cliquez sur l’icône de personne de la barre Winy, puis choisissez « {n} »", tr: "Winy çubuğundaki kişi simgesine tıklayın, sonra \"{n}\" seçin", tw: "按一下 Winy 工作列上的人形圖示，然後選擇「{n}」", ko: "Winy 작업 표시줄의 사람 아이콘을 누른 다음 \"{n}\"을 선택하세요", uk: "Натисніть значок з людиною на панелі Winy, потім виберіть «{n}»", id: "Klik ikon orang di taskbar Winy, lalu pilih \"{n}\"").replace("{n}", lend::NAME)
    } else {
        tf!("На экране входа выберите «{}»", "On the sign-in screen choose \"{}\"", ja: "サインイン画面で「{}」を選びます", pt: "Na tela de entrada escolha \"{}\"", zh: "在登录屏幕上选择“{}”", es: "En la pantalla de inicio elige «{}»", de: "Wählen Sie auf dem Anmeldebildschirm „{}“", fr: "Sur l’écran de connexion, choisissez « {} »", tr: "Oturum açma ekranında \"{}\" seçin", tw: "在登入畫面選擇「{}」", ko: "로그인 화면에서 \"{}\"을 선택하세요", uk: "На екрані входу виберіть «{}»", id: "Di layar masuk, pilih \"{}\"", lend::NAME)
    }, String::new()));
    if let Some(p) = lend::password() {
        out.push(Row::Info(t!("Пароль для него: этого требуют правила компьютера", "Its password: the rules of this PC demand one", ja: "パスワード（この PC の規則で必要）", pt: "A senha dele: as regras do PC exigem uma", zh: "其密码：本机规则要求设置", es: "Su contraseña: las reglas del PC la exigen", de: "Kennwort: die Regeln des PCs verlangen eines", fr: "Son mot de passe : les règles du PC l’exigent", tr: "Parolası: bilgisayarın kuralları istiyor", tw: "其密碼：本機規則要求設定", ko: "비밀번호: 이 PC의 규칙에 필요합니다", uk: "Його пароль: цього вимагають правила комп’ютера", id: "Kata sandinya: aturan laptop ini mewajibkan").into(), p));
    }
    out.push(Row::Info(t!("Интернет, печать, загрузки и чужие файлы работают как обычно", "Internet, printing, downloads and that person's own files work as usual", ja: "インターネット、印刷、ダウンロード、相手のファイルは通常どおり使えます", pt: "Internet, impressão, downloads e os arquivos da pessoa funcionam normalmente", zh: "上网、打印、下载和对方自己的文件照常使用", es: "Internet, impresión, descargas y sus propios archivos funcionan como siempre", de: "Internet, Drucken, Downloads und eigene Dateien der Person gehen wie gewohnt", fr: "Internet, impression, téléchargements et ses propres fichiers marchent comme d’habitude", tr: "İnternet, yazdırma, indirme ve kişinin kendi dosyaları her zamanki gibi çalışır", tw: "上網、列印、下載和對方自己的檔案照常使用", ko: "인터넷, 인쇄, 다운로드와 상대방의 파일은 평소처럼 쓸 수 있습니다", uk: "Інтернет, друк, завантаження і файли цієї людини працюють як завжди", id: "Internet, cetak, unduhan, dan berkas milik peminjam tetap normal").into(), String::new()));
    out.push(Row::Info(t!("Чтобы вернуться, выберите свою учётную запись: Windows спросит PIN или отпечаток", "To come back choose your own account: Windows asks for your PIN or finger", ja: "戻るには自分のアカウントを選びます。PIN または指紋を求められます", pt: "Para voltar, escolha sua conta: o Windows pede o PIN ou a digital", zh: "要返回，请选择您的帐户：Windows 会要求 PIN 或指纹", es: "Para volver elige tu cuenta: Windows pide el PIN o la huella", de: "Zurück geht es mit Ihrem eigenen Konto: Windows fragt nach PIN oder Finger", fr: "Pour revenir, choisissez votre compte : Windows demande le code PIN ou l’empreinte", tr: "Dönmek için kendi hesabınızı seçin: Windows PIN veya parmak izi ister", tw: "要返回，請選擇您的帳戶：Windows 會要求 PIN 或指紋", ko: "돌아오려면 내 계정을 선택하세요. Windows가 PIN이나 지문을 묻습니다", uk: "Щоб повернутися, виберіть свій обліковий запис: Windows запитає PIN або відбиток", id: "Untuk kembali, pilih akun Anda: Windows meminta PIN atau sidik jari").into(), String::new()));
    out.push(Row::Header(String::new()));
    out.push(Row::Item(t!("Больше не одалживать", "Stop lending", ja: "貸し出しをやめる", pt: "Parar de emprestar", zh: "停止借出", es: "Dejar de prestar", de: "Nicht mehr verleihen", fr: "Ne plus prêter", tr: "Ödünç vermeyi bırak", tw: "停止借出", ko: "빌려주기 중지", uk: "Більше не позичати", id: "Berhenti meminjamkan").into(), String::new(), Cmd::LendOff));
    out
}

/// Uploads of office documents: which sites may have them.
fn sites() -> Vec<Row> {
    let mut out = vec![Row::Header(t!("Сайты, куда можно загружать рабочие документы", "Sites that may get office documents", ja: "業務文書をアップロードできるサイト", pt: "Sites que podem receber documentos do trabalho", zh: "可接收办公文档的网站", es: "Sitios que pueden recibir documentos de trabajo", de: "Seiten, die Arbeitsdokumente bekommen dürfen", fr: "Sites autorisés à recevoir des documents de travail", tr: "İş belgesi alabilecek siteler", tw: "可接收辦公文件的網站", ko: "업무 문서를 받을 수 있는 사이트", uk: "Сайти, куди можна завантажувати робочі документи", id: "Situs yang boleh menerima dokumen kantor").into())];
    for s in lend::sites() {
        out.push(Row::Item(s.clone(), t!("Убрать", "Remove", ja: "削除", pt: "Remover", zh: "移除", es: "Quitar", de: "Entfernen", fr: "Retirer", tr: "Kaldır", tw: "移除", ko: "제거", uk: "Прибрати", id: "Keluarkan").into(), Cmd::OfficeSite(s)));
    }
    out.push(Row::Cycle(t!("Добавить сайт…", "Add a site…", ja: "サイトを追加…", pt: "Adicionar um site…", zh: "添加网站…", es: "Añadir un sitio…", de: "Seite hinzufügen…", fr: "Ajouter un site…", tr: "Site ekle…", tw: "新增網站…", ko: "사이트 추가…", uk: "Додати сайт…", id: "Tambah situs…").into(), String::new, Op::OfficeAdd));
    // said as it is: only what has been seen to work
    let firefox = winy_common::office_check::firefox::ours() == Some(true);
    out.push(Row::Info(if firefox {
        t!("В Firefox рабочие документы не попадут на другие сайты. В других браузерах этого пока нет", "In Firefox office documents do not go to any other site. Other browsers do not have this yet", ja: "Firefox では他のサイトに業務文書をアップロードできません。ほかのブラウザーは未対応です", pt: "No Firefox, documentos do trabalho não vão para outros sites. Outros navegadores ainda não têm isso", zh: "在 Firefox 中，办公文档不会上传到其他网站。其他浏览器暂不支持", es: "En Firefox los documentos de trabajo no llegan a otros sitios. Otros navegadores aún no lo tienen", de: "In Firefox gelangen Arbeitsdokumente auf keine andere Seite. Andere Browser können das noch nicht", fr: "Dans Firefox, les documents de travail ne vont sur aucun autre site. Les autres navigateurs ne le font pas encore", tr: "Firefox'ta iş belgeleri başka sitelere gitmez. Diğer tarayıcılarda bu henüz yok", tw: "在 Firefox 中，辦公文件不會上傳到其他網站。其他瀏覽器尚不支援", ko: "Firefox에서는 업무 문서가 다른 사이트로 올라가지 않습니다. 다른 브라우저는 아직 지원하지 않습니다", uk: "У Firefox робочі документи не потраплять на інші сайти. В інших браузерах цього поки немає", id: "Di Firefox, dokumen kantor tidak bisa diunggah ke situs lain. Browser lain belum bisa")
    } else {
        t!("Проверка загрузок не работает: нужна панель Winy", "Uploads are not checked: this needs the Winy taskbar", ja: "アップロードは確認されません。Winy のタスク バーが必要です", pt: "Os envios não são verificados: é preciso a barra do Winy", zh: "未检查上传：需要 Winy 任务栏", es: "Las subidas no se comprueban: hace falta la barra de Winy", de: "Uploads werden nicht geprüft: dafür ist die Winy-Leiste nötig", fr: "Les envois ne sont pas vérifiés : il faut la barre Winy", tr: "Yüklemeler denetlenmiyor: Winy çubuğu gerekir", tw: "未檢查上傳：需要 Winy 工作列", ko: "업로드를 확인하지 않습니다. Winy 작업 표시줄이 필요합니다", uk: "Завантаження не перевіряються: потрібна панель Winy", id: "Unggahan belum diperiksa: perlu taskbar Winy")
    }.into(), String::new()));
    out
}

fn set_sites(list: Vec<String>) {
    start(format!("lend sites {}", list.join(" ")));
}

/// False: not a site name.
pub(crate) fn office_add(typed: &str) -> bool {
    let Some(site) = winy_common::upload_guard::domain(typed) else { return false };
    let mut all = lend::sites();
    if !all.contains(&site) {
        all.push(site);
        set_sites(all);
    }
    true
}

pub(crate) fn office_remove(site: &str) {
    set_sites(lend::sites().into_iter().filter(|s| s != site).collect());
}

fn set(folders: Vec<String>) {
    start(lend::command(&folders));
}

fn start(args: String) {
    if BUSY.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        // what went wrong stands in the list, except that the question for administrator rights was answered with no
        let _ = run_elevated_hidden(&winy_common::install::self_exe(), &args);
        BUSY.store(false, Relaxed);
        winy_common::notices::tell(); // the bar shows its mark, or takes it away
        ping();
    });
}

pub(crate) fn lend_add(folder: String) {
    let mut all = lend::folders();
    all.push(folder);
    set(all);
}

pub(crate) fn lend_remove(folder: &str) {
    set(lend::folders().into_iter().filter(|f| f != folder).collect());
}

pub(crate) fn lend_pick(hwnd: HWND) {
    if let Some(f) = sys::pick_folder(hwnd) {
        lend_add(f);
    }
}

pub(crate) fn lend_off() {
    set(vec![]);
}

/// The card's picture: a person, and a hand held out below.
pub(super) unsafe fn person(g: *mut windows_sys::Win32::Graphics::GdiPlus::GpGraphics, pen: *mut windows_sys::Win32::Graphics::GdiPlus::GpPen, ax: &dyn Fn(f32) -> f32, ay: &dyn Fn(f32) -> f32, k: f32) {
    unsafe {
        super::icons::stroke_arc(g, pen, ax(12.0), ay(7.4), 3.8 * k, 0.0, 360.0, true);
        super::icons::stroke_arc(g, pen, ax(12.0), ay(20.6), 7.4 * k, 180.0, 180.0, false);
        super::icons::stroke_poly(g, pen, &[(ax(4.6), ay(20.6)), (ax(19.4), ay(20.6))], false);
    }
}
