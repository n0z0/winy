//! Apps of Microsoft that run all the time without being asked: Widgets, Copilot, Teams, OneDrive and Edge. Each is removed for this
//! account (Edge for all) after a second click, and can be installed again from Microsoft. Nothing goes while OneDrive holds the only copy of a file.
use super::{App, apps};
use crate::*;
use std::os::windows::{fs::MetadataExt, process::CommandExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use winy_common::{edge, launch, reg};

const PACKAGES: &str = r"HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
const ONEDRIVE: &str = "OneDrive";
const EDGE: &str = "Microsoft Edge";
/// The name on the page and the packages behind it.
const APPS: [(&str, &[&str]); 3] = [
    ("Widgets", &["MicrosoftWindows.Client.WebExperience"]),
    ("Copilot", &["Microsoft.Copilot", "Microsoft.Windows.Ai.Copilot.Provider"]),
    ("Teams", &["MSTeams", "MicrosoftTeams"]),
];
static BUSY: AtomicBool = AtomicBool::new(false);

fn is_one_of(package: &str, names: &[&str]) -> bool {
    package.split('_').next().is_some_and(|n| names.contains(&n))
}

fn onedrive(list: &[App]) -> Option<&App> {
    list.iter().find(|a| a.name == "Microsoft OneDrive")
}

/// The top of the Apps page: only what is there.
pub fn rows(list: &[App]) -> Vec<Row> {
    let packages = reg::subkeys(PACKAGES);
    let mut out: Vec<Row> = APPS.iter().filter(|(_, names)| packages.iter().any(|p| is_one_of(p, names))).map(|(name, _)| row(name, String::new())).collect();
    out.extend(onedrive(list).map(|a| row(ONEDRIVE, a.uninstall.clone())));
    if edge::here() {
        out.push(row(EDGE, String::new()));
        out.push(Row::Info(t!("Сначала перенесите из Edge пароли и избранное", "Move your passwords and favorites out of Edge first", ja: "先に Edge のパスワードとお気に入りを移してください", pt: "Antes, tire do Edge suas senhas e favoritos", zh: "请先从 Edge 转移密码和收藏夹", es: "Antes saque de Edge sus contraseñas y favoritos", de: "Holen Sie zuerst Ihre Passwörter und Favoriten aus Edge", fr: "Sortez d’abord vos mots de passe et favoris d’Edge", tr: "Önce parolalarınızı ve sık kullanılanlarınızı Edge’den taşıyın", tw: "請先從 Edge 移出密碼和我的最愛", ko: "먼저 Edge에서 암호와 즐겨찾기를 옮기세요", uk: "Спочатку перенесіть з Edge паролі та вибране", id: "Pindahkan dulu sandi dan bookmark dari Edge").into(), String::new()));
    }
    if !out.is_empty() {
        out.insert(0, Row::Header(t!("Работают в фоне без вашей просьбы", "Running in the background without being asked", ja: "頼んでいないのにバックグラウンドで動くアプリ", pt: "Rodam em segundo plano sem você pedir", zh: "未经请求就在后台运行", es: "Funcionan en segundo plano sin que lo pidas", de: "Laufen ungefragt im Hintergrund", fr: "Tournent en arrière-plan sans qu’on le demande", tr: "İstenmeden arka planda çalışanlar", tw: "未經要求就在背景執行", ko: "요청하지 않아도 백그라운드에서 실행되는 앱", uk: "Працюють у фоні без вашого прохання", id: "Berjalan di latar belakang tanpa diminta").into()));
    }
    if edge::away() {
        // it may be back for up to an hour: then it can be allowed to stay
        out.push(Row::Item(if edge::here() { EDGE.into() } else { t!("Edge удалён и сам не вернётся", "Edge is removed and does not come back by itself", ja: "Edge は削除済みで、自動では戻りません", pt: "O Edge foi removido e não volta sozinho", zh: "Edge 已移除，不会自行恢复", es: "Edge se quitó y no vuelve solo", de: "Edge ist entfernt und kommt nicht von selbst zurück", fr: "Edge est supprimé et ne revient pas tout seul", tr: "Edge kaldırıldı ve kendiliğinden geri gelmez", tw: "Edge 已移除，不會自行恢復", ko: "Edge를 제거했으며 저절로 돌아오지 않습니다", uk: "Edge видалено, і сам він не повернеться", id: "Edge sudah dihapus dan tidak kembali sendiri").into() }, t!("Разрешить снова", "Allow it again", ja: "再び許可する", pt: "Permitir de novo", zh: "重新允许", es: "Permitir de nuevo", de: "Wieder erlauben", fr: "Autoriser à nouveau", tr: "Yeniden izin ver", tw: "重新允許", ko: "다시 허용", uk: "Дозволити знову", id: "Izinkan lagi").into(), Cmd::RemoveBackground(EDGE, "back".into())));
    }
    out
}

fn row(name: &'static str, command: String) -> Row {
    Row::Item(name.into(), t!("Удалить", "Remove", ja: "削除", pt: "Remover", zh: "移除", es: "Quitar", de: "Entfernen", fr: "Retirer", tr: "Kaldır", tw: "移除", ko: "제거", uk: "Видалити", id: "Hapus").into(), Cmd::RemoveBackground(name, command))
}

pub fn remove(name: &'static str, command: String) {
    if BUSY.swap(true, SeqCst) {
        return;
    }
    note(tf!("Удаляется: {}…", "Removing {}…", ja: "{} を削除しています…", pt: "Removendo {}…", zh: "正在移除 {}…", es: "Quitando {}…", de: "{} wird entfernt …", fr: "Suppression de {}…", tr: "{} kaldırılıyor…", tw: "正在移除 {}…", ko: "{} 제거 중…", uk: "Видаляється: {}…", id: "Menghapus {}…", name));
    std::thread::spawn(move || {
        let said = match name {
            ONEDRIVE => remove_onedrive(&command),
            EDGE => set_edge(command == "back"),
            _ => remove_package(name),
        };
        BUSY.store(false, SeqCst);
        apps::read_programs(ping);
        note(said);
    });
}

fn failed(name: &str) -> String {
    tf!("Не удалось удалить: {}", "{} could not be removed", ja: "{} を削除できませんでした", pt: "Não foi possível remover {}", zh: "无法移除 {}", es: "No se pudo quitar {}", de: "{} konnte nicht entfernt werden", fr: "Impossible de supprimer {}", tr: "{} kaldırılamadı", tw: "無法移除 {}", ko: "{}을(를) 제거하지 못했습니다", uk: "Не вдалося видалити: {}", id: "{} tidak bisa dihapus", name)
}

fn removed(name: &str) -> String {
    tf!("Удалено: {}", "{} is removed", ja: "{} を削除しました", pt: "{} foi removido", zh: "已移除 {}", es: "Se quitó {}", de: "{} ist entfernt", fr: "{} est supprimé", tr: "{} kaldırıldı", tw: "已移除 {}", ko: "{}을(를) 제거했습니다", uk: "Видалено: {}", id: "{} sudah dihapus", name)
}

/// For the whole PC, so Winy.exe does it with administrator rights.
fn set_edge(back: bool) -> String {
    let hold = if back { None } else { edge::hold() };
    match hold {
        Some(edge::Hold::Alone) => return t!("Edge — единственный браузер. Сначала установите другой, например Firefox.", "Edge is the only browser. Install another one first, such as Firefox.", ja: "ブラウザーは Edge だけです。先に Firefox などを入れてください。", pt: "O Edge é o único navegador. Instale outro antes, como o Firefox.", zh: "Edge 是唯一的浏览器。请先安装其他浏览器，例如 Firefox。", es: "Edge es el único navegador. Instale antes otro, como Firefox.", de: "Edge ist der einzige Browser. Installieren Sie zuerst einen anderen, etwa Firefox.", fr: "Edge est le seul navigateur. Installez-en d’abord un autre, comme Firefox.", tr: "Edge tek tarayıcı. Önce Firefox gibi başka bir tarayıcı yükleyin.", tw: "Edge 是唯一的瀏覽器。請先安裝其他瀏覽器，例如 Firefox。", ko: "Edge가 유일한 브라우저입니다. 먼저 Firefox 같은 다른 브라우저를 설치하세요.", uk: "Edge — єдиний браузер. Спочатку встановіть інший, наприклад Firefox.", id: "Edge satu-satunya browser di sini. Pasang dulu yang lain, misalnya Firefox.").into(),
        Some(edge::Hold::Default) => return t!("Ссылки открываются в Edge. Сначала выберите другой браузер в приложениях по умолчанию.", "Links open in Edge. Choose another browser in the default apps first.", ja: "リンクは Edge で開きます。先に既定のアプリで別のブラウザーを選んでください。", pt: "Os links abrem no Edge. Antes, escolha outro navegador nos aplicativos padrão.", zh: "链接在 Edge 中打开。请先在默认应用中选择其他浏览器。", es: "Los enlaces se abren en Edge. Elija antes otro navegador en las aplicaciones predeterminadas.", de: "Links öffnen sich in Edge. Wählen Sie zuerst bei den Standard-Apps einen anderen Browser.", fr: "Les liens s’ouvrent dans Edge. Choisissez d’abord un autre navigateur dans les applications par défaut.", tr: "Bağlantılar Edge’de açılıyor. Önce varsayılan uygulamalarda başka bir tarayıcı seçin.", tw: "連結會在 Edge 中開啟。請先在預設應用程式中選擇其他瀏覽器。", ko: "링크가 Edge에서 열립니다. 먼저 기본 앱에서 다른 브라우저를 선택하세요.", uk: "Посилання відкриваються в Edge. Спочатку виберіть інший браузер у програмах за замовчуванням.", id: "Tautan masih dibuka dengan Edge. Pilih dulu browser lain di aplikasi bawaan.").into(),
        None => {}
    }
    let ran = crate::rows::run_elevated_hidden(&winy_common::install::self_exe(), if back { "edge back" } else { "edge off" });
    if !matches!(ran, Ok(0)) {
        failed(EDGE)
    } else if back {
        t!("Edge можно установить снова", "Edge can be installed again", ja: "Edge を再びインストールできます", pt: "O Edge pode ser instalado de novo", zh: "可以重新安装 Edge", es: "Edge se puede instalar de nuevo", de: "Edge kann wieder installiert werden", fr: "Edge peut être réinstallé", tr: "Edge yeniden yüklenebilir", tw: "可以重新安裝 Edge", ko: "Edge를 다시 설치할 수 있습니다", uk: "Edge можна встановити знову", id: "Edge bisa dipasang lagi").into()
    } else {
        removed(EDGE)
    }
}

fn remove_package(name: &str) -> String {
    const NO_WINDOW: u32 = 0x0800_0000;
    let names = APPS.iter().find(|a| a.0 == name).map_or(&[][..], |a| a.1);
    let script = format!("$ErrorActionPreference='Stop'; '{}' -split ',' | ForEach-Object {{ Get-AppxPackage -Name $_ }} | Remove-AppxPackage", names.join(","));
    let ran = std::process::Command::new(launch::system_program("powershell.exe")).args(["-NoProfile", "-NonInteractive", "-Command", &script]).creation_flags(NO_WINDOW).output();
    if ran.is_ok_and(|o| o.status.success()) {
        removed(name)
    } else {
        failed(name)
    }
}

fn below(path: &str, folder: &str) -> bool {
    let (p, f) = (path.to_lowercase(), folder.trim_end_matches('\\').to_lowercase());
    !f.is_empty() && p.strip_prefix(&f).is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
}

/// Desktop, Documents and the like that OneDrive keeps in its own folder ("backup").
fn holds_known_folders(folder: &str) -> bool {
    const SHELL: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";
    ["Desktop", "Personal", "My Pictures", "My Music", "My Video"].iter().filter_map(|v| reg::get_text(SHELL, v)).any(|p| below(&apps::expand(&p), folder))
}

/// A file or folder whose content is only in the cloud. What cannot be read counts: it may be one.
fn only_in_cloud(folder: &Path) -> bool {
    const REMOTE: u32 = 0x1000 | 0x0004_0000 | 0x0040_0000; // OFFLINE, RECALL_ON_OPEN, RECALL_ON_DATA_ACCESS
    let mut todo = vec![folder.to_path_buf()];
    while let Some(dir) = todo.pop() {
        let list = match std::fs::read_dir(&dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return true,
            Ok(l) => l,
        };
        for f in list {
            // the metadata comes with the listing: nothing is downloaded
            let Some((path, m)) = f.ok().and_then(|f| Some((f.path(), f.metadata().ok()?))) else { return true };
            if m.file_attributes() & REMOTE != 0 {
                return true;
            }
            if m.is_dir() {
                todo.push(path);
            }
        }
    }
    false
}

fn folders() -> Vec<String> {
    const ACCOUNTS: &str = r"HKCU\Software\Microsoft\OneDrive\Accounts";
    let mut all: Vec<String> = reg::subkeys(ACCOUNTS).iter().filter_map(|a| reg::get_text(&format!(r"{ACCOUNTS}\{a}"), "UserFolder")).collect();
    all.extend(std::env::var("OneDrive"));
    all.retain(|f| !f.trim().is_empty());
    all.sort();
    all.dedup();
    all
}

fn remove_onedrive(command: &str) -> String {
    let folders = folders();
    if folders.iter().any(|f| holds_known_folders(f)) {
        return t!("OneDrive хранит ваш рабочий стол или документы. Сначала отключите резервное копирование в его параметрах.", "OneDrive holds your Desktop or Documents. Turn off its backup in its settings first.", ja: "OneDrive がデスクトップやドキュメントを保管しています。先に OneDrive の設定でバックアップをオフにしてください。", pt: "O OneDrive guarda sua Área de Trabalho ou seus Documentos. Desative antes o backup nas configurações dele.", zh: "OneDrive 保存着你的桌面或文档。请先在其设置中关闭备份。", es: "OneDrive guarda tu Escritorio o tus Documentos. Desactiva antes la copia de seguridad en su configuración.", de: "OneDrive enthält Ihren Desktop oder Ihre Dokumente. Schalten Sie zuerst dort die Sicherung aus.", fr: "OneDrive contient votre Bureau ou vos Documents. Désactivez d’abord la sauvegarde dans ses paramètres.", tr: "OneDrive Masaüstünüzü veya Belgelerinizi tutuyor. Önce ayarlarından yedeklemeyi kapatın.", tw: "OneDrive 保存著您的桌面或文件。請先在其設定中關閉備份。", ko: "OneDrive에 바탕 화면이나 문서가 있습니다. 먼저 OneDrive 설정에서 백업을 끄세요.", uk: "OneDrive зберігає ваш робочий стіл або документи. Спершу вимкніть резервне копіювання в його параметрах.", id: "OneDrive menyimpan Desktop atau Dokumen Anda. Matikan dulu pencadangannya di pengaturan OneDrive.").into();
    }
    if folders.iter().any(|f| only_in_cloud(&PathBuf::from(f))) {
        return t!("Часть файлов есть только в облаке OneDrive. Сначала сохраните их на этом компьютере.", "Some files are only in OneDrive's cloud. Keep them on this PC first.", ja: "一部のファイルは OneDrive のクラウドにしかありません。先にこの PC に保存してください。", pt: "Alguns arquivos estão só na nuvem do OneDrive. Guarde-os antes neste PC.", zh: "部分文件只存在于 OneDrive 云端。请先将它们保留在此电脑上。", es: "Algunos archivos están solo en la nube de OneDrive. Guárdalos antes en este PC.", de: "Einige Dateien liegen nur in der OneDrive-Cloud. Behalten Sie sie zuerst auf diesem PC.", fr: "Certains fichiers ne sont que dans le nuage OneDrive. Conservez-les d’abord sur ce PC.", tr: "Bazı dosyalar yalnızca OneDrive bulutunda. Önce bu bilgisayarda saklayın.", tw: "部分檔案只存在於 OneDrive 雲端。請先將它們保留在此電腦上。", ko: "일부 파일은 OneDrive 클라우드에만 있습니다. 먼저 이 PC에 보관하세요.", uk: "Деякі файли є лише в хмарі OneDrive. Спершу збережіть їх на цьому комп’ютері.", id: "Sebagian berkas hanya ada di cloud OneDrive. Simpan dulu di PC ini.").into();
    }
    if !apps::uninstall(command) {
        return failed(ONEDRIVE);
    }
    t!("OneDrive удаляется. Файлы остаются в своей папке.", "OneDrive is being removed. Your files stay in their folder.", ja: "OneDrive を削除しています。ファイルは元のフォルダーに残ります。", pt: "O OneDrive está sendo removido. Seus arquivos ficam na pasta.", zh: "正在移除 OneDrive。文件会留在原文件夹中。", es: "Se está quitando OneDrive. Tus archivos se quedan en su carpeta.", de: "OneDrive wird entfernt. Ihre Dateien bleiben in ihrem Ordner.", fr: "OneDrive est en cours de suppression. Vos fichiers restent dans leur dossier.", tr: "OneDrive kaldırılıyor. Dosyalarınız klasöründe kalır.", tw: "正在移除 OneDrive。檔案會留在原資料夾中。", ko: "OneDrive를 제거하는 중입니다. 파일은 폴더에 그대로 남습니다.", uk: "OneDrive видаляється. Файли залишаються у своїй папці.", id: "OneDrive sedang dihapus. Berkas Anda tetap di foldernya.").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_named_packages_are_meant() {
        assert!(is_one_of("MSTeams_25017.203_x64__8wekyb3d8bbwe", APPS[2].1));
        assert!(!is_one_of("Microsoft.CopilotPlus_1.0_x64__x", APPS[1].1) && !is_one_of("", APPS[0].1));
    }

    #[test]
    fn a_folder_inside_onedrive_is_seen() {
        let one = r"C:\Users\A\OneDrive";
        assert!(below(r"c:\users\a\onedrive\Desktop", one) && below(one, r"C:\Users\A\OneDrive\"));
        assert!(!below(r"C:\Users\A\OneDrive - Work\Desktop", one) && !below(r"C:\Users\A\Desktop", one) && !below(r"C:\x", ""));
    }

    #[test]
    fn files_on_this_pc_do_not_hold_the_removal_back() {
        let d = std::env::temp_dir().join(format!("winy-cloud-{}", std::process::id()));
        assert!(!only_in_cloud(&d), "no folder, no files");
        std::fs::create_dir_all(d.join("sub")).unwrap();
        std::fs::write(d.join(r"sub\a.txt"), b"a").unwrap();
        assert!(!only_in_cloud(&d));
        std::process::Command::new("attrib").arg("+O").arg(d.join(r"sub\a.txt")).status().unwrap();
        let offline = std::fs::metadata(d.join(r"sub\a.txt")).unwrap().file_attributes() & 0x1000 != 0;
        assert_eq!(only_in_cloud(&d), offline);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
