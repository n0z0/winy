//! What the person is told, by the bar and by the browser's extension.
use super::rule;
use crate::{t, tf, upload_guard};

/// "https://www.scribd.com/upload" -> "Scribd".
pub fn site(url: &str) -> String {
    let host = rule::host(url).unwrap_or_default();
    upload_guard::name(host.strip_prefix("www.").unwrap_or(&host)).to_string()
}

pub fn refused(url: &str) -> String {
    let site = site(url);
    tf!("Это рабочий документ, поэтому его нельзя загрузить на {site}. Выберите другой файл.", "This is an office document, so it cannot be uploaded to {site}. Choose another file.", ja: "業務文書のため {site} にはアップロードできません。別のファイルを選んでください。", pt: "Este é um documento do trabalho e não pode ser enviado para {site}. Escolha outro arquivo.", zh: "这是办公文档，不能上传到 {site}。请选择其他文件。", es: "Es un documento de trabajo y no se puede subir a {site}. Elige otro archivo.", de: "Das ist ein Arbeitsdokument und kann nicht zu {site} hochgeladen werden. Wählen Sie eine andere Datei.", fr: "C’est un document de travail, il ne peut pas être envoyé sur {site}. Choisissez un autre fichier.", tr: "Bu bir iş belgesi, {site} sitesine yüklenemez. Başka bir dosya seçin.", tw: "這是辦公文件，不能上傳到 {site}。請選擇其他檔案。", ko: "업무 문서이므로 {site}에 업로드할 수 없습니다. 다른 파일을 선택하세요.", uk: "Це робочий документ, тому його не можна завантажити на {site}. Виберіть інший файл.", id: "Ini dokumen kantor, jadi tidak bisa diunggah ke {site}. Pilih berkas lain.")
}

pub fn unsure(url: &str) -> String {
    let site = site(url);
    tf!("Winy не смогла проверить этот файл. Не загружайте его на {site}, если он рабочий.", "Winy could not check this file. Do not upload it to {site} if it is from your office.", ja: "このファイルを確認できませんでした。業務文書なら {site} にアップロードしないでください。", pt: "O Winy não conseguiu verificar este arquivo. Não o envie para {site} se for do trabalho.", zh: "Winy 无法检查此文件。如果是办公文件，请勿上传到 {site}。", es: "Winy no pudo comprobar este archivo. No lo subas a {site} si es del trabajo.", de: "Winy konnte diese Datei nicht prüfen. Laden Sie sie nicht zu {site} hoch, wenn sie von der Arbeit ist.", fr: "Winy n’a pas pu vérifier ce fichier. Ne l’envoyez pas sur {site} s’il vient du travail.", tr: "Winy bu dosyayı denetleyemedi. İş dosyasıysa {site} sitesine yüklemeyin.", tw: "Winy 無法檢查此檔案。如果是辦公檔案，請勿上傳到 {site}。", ko: "Winy가 이 파일을 확인하지 못했습니다. 업무 파일이면 {site}에 업로드하지 마세요.", uk: "Winy не змогла перевірити цей файл. Не завантажуйте його на {site}, якщо він робочий.", id: "Winy tidak bisa memeriksa berkas ini. Jangan unggah ke {site} kalau ini berkas kantor.")
}

pub fn upload() -> &'static str {
    t!("Загрузить", "Upload", ja: "アップロード", pt: "Enviar", zh: "上传", es: "Subir", de: "Hochladen", fr: "Envoyer", tr: "Yükle", tw: "上傳", ko: "업로드", uk: "Завантажити", id: "Unggah")
}

pub fn cancel() -> &'static str {
    t!("Отмена", "Cancel", ja: "キャンセル", pt: "Cancelar", zh: "取消", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", tw: "取消", ko: "취소", uk: "Скасувати", id: "Batal")
}
