//! What Microsoft Defender does not check: the lists on the page "Virus & threat protection", and the dangerous ones that the bar
//! noticed (`common::exclusions`). Taken out with administrator rights, and put back from there too.
use super::{defender::blocked_text, ops::{dispatch_op, is_admin, valid_exclusion}, wmi::{patiently, soon, wmi_mp_exclusion, wmi_str_list}, *};
use windows::Win32::System::Wmi::IWbemClassObject;
use winy_common::{exclusions::{self, List, Places, TAKEN, risk}, notices::{self, Notice}, reg};

pub(super) type Listed = Vec<(List, String)>;

/// None: Defender does not show them to a program without administrator rights.
pub(super) fn read(preference: &IWbemClassObject) -> Option<Listed> {
    let mut all = vec![];
    for list in List::ALL {
        match wmi_str_list(preference, list.property()) {
            Some(v) => all.extend(v.into_iter().map(|v| (list, v))),
            None if !is_admin() => return None,
            None => {} // none of this kind
        }
    }
    Some(all)
}

fn name(list: List, value: &str) -> String {
    format!("{}|{value}", list.code())
}

/// As administrator: what Defender's own list has.
fn listed(list: List, value: &str) -> Option<exclusions::Entry> {
    exclusions::local().into_iter().find(|e| e.list == list && e.value.eq_ignore_ascii_case(value))
}

fn leave_out(list: List, value: &str) -> bool {
    patiently(|| wmi_mp_exclusion(true, list.property(), value) && soon(|| listed(list, value).is_some()))
}

/// As administrator. What is taken out is kept first, so that it can be put back. One that somebody took out already is fine too, and
/// is not ours to put back.
pub(super) fn take_out(list: List, value: &str) -> bool {
    let there = || listed(list, value);
    if exclusions::readable() {
        match there() {
            None => return true,
            Some(e) if e.policy => return false,
            _ => {}
        }
    }
    let name = name(list, value);
    if !reg::set_text(TAKEN, &name, &notices::now_ms().to_string()) {
        return false;
    }
    let gone = || exclusions::readable() && there().is_none();
    let ok = patiently(|| gone() || wmi_mp_exclusion(false, list.property(), value) && soon(gone));
    if !ok {
        reg::delete_value(TAKEN, &name);
    }
    ok
}

/// Only what Winy took out.
pub(super) fn put_back(list: List, value: &str) -> bool {
    let name = name(list, value);
    let ok = reg::exists(TAKEN, Some(&name)) && leave_out(list, value) && reg::delete_value(TAKEN, &name);
    reg::delete_empty_key(TAKEN);
    ok
}

/// A folder is added only when it leaves the rest of the PC checked. The window picks a real one: no `*`, no `%name%`.
fn fine(path: &str) -> bool {
    !path.contains(['*', '?', '%']) && risk(List::Path, path, &Places::here()).is_none()
}

pub(super) fn add(path: &str) -> bool {
    fine(path) && leave_out(List::Path, path)
}

pub(crate) fn add_exclusion(path: String) {
    if !valid_exclusion(&path) {
        return;
    }
    if !fine(&path) {
        return note(too_much().into());
    }
    dispatch_op(SecOp::AddExclusion(path), t!("Исключение добавлено", "Exclusion added", ja: "除外を追加しました", pt: "Exclusão adicionada", zh: "已添加排除项", es: "Exclusión añadida", de: "Ausschluss hinzugefügt", fr: "Exclusion ajoutée", tr: "Dışlama eklendi", tw: "已新增排除項目", ko: "제외 항목이 추가됨", uk: "Виключення додано", id: "Pengecualian ditambahkan").into(), blocked_text());
}

pub(crate) fn remove_exclusion(list: List, value: String) {
    if valid_exclusion(&value) {
        let done = format!("{}: {}", t!("Исключение удалено", "Exclusion removed", ja: "除外を削除しました", pt: "Exclusão removida", zh: "已移除排除项", es: "Exclusión eliminada", de: "Ausschluss entfernt", fr: "Exclusion supprimée", tr: "Dışlama kaldırıldı", tw: "已移除排除項目", ko: "제외 항목이 제거됨", uk: "Виключення видалено", id: "Pengecualian dihapus"), exclusions::text(list, &value));
        dispatch_op(SecOp::RemoveExclusion(list, value), done, blocked_text());
    }
}

pub(crate) fn exclusion_back(list: List, value: String) {
    dispatch_op(SecOp::ExclusionBack(list, value), t!("Исключение добавлено", "Exclusion added", ja: "除外を追加しました", pt: "Exclusão adicionada", zh: "已添加排除项", es: "Exclusión añadida", de: "Ausschluss hinzugefügt", fr: "Exclusion ajoutée", tr: "Dışlama eklendi", tw: "已新增排除項目", ko: "제외 항목이 추가됨", uk: "Виключення додано", id: "Pengecualian ditambahkan").into(), blocked_text());
}

/// The lists on the page of Defender: folders as they are, the rest in words.
pub(super) fn rows(listed: Option<&Listed>, available: bool) -> Vec<Row> {
    const SHOWN: usize = 20;
    let Some(all) = listed else {
        return if available && !is_admin() { vec![Row::Info(t!("Список исключений", "Saved exclusions", ja: "保存済みの除外", pt: "Exclusões salvas", zh: "已保存的排除项", es: "Exclusiones guardadas", de: "Gespeicherte Ausschlüsse", fr: "Exclusions enregistrées", tr: "Kayıtlı dışlamalar", tw: "已儲存的排除項目", ko: "저장된 제외 항목", uk: "Список винятків", id: "Pengecualian tersimpan").into(), t!("Нужны права администратора", "Administrator required", ja: "管理者権限が必要です", pt: "Requer administrador", zh: "需要管理员权限", es: "Requiere administrador", de: "Administrator erforderlich", fr: "Administrateur requis", tr: "Yönetici gerekiyor", tw: "需要系統管理員權限", ko: "관리자 권한 필요", uk: "Потрібні права адміністратора", id: "Perlu administrator").into())] } else { vec![] };
    };
    if all.is_empty() {
        return vec![Row::Info(t!("Исключений нет", "No folder exclusions", ja: "除外フォルダーはありません", pt: "Sem exclusões de pasta", zh: "无文件夹排除项", es: "Sin exclusiones de carpeta", de: "Keine Ordnerausschlüsse", fr: "Aucune exclusion de dossier", tr: "Klasör dışlaması yok", tw: "沒有資料夾排除項目", ko: "폴더 제외 항목 없음", uk: "Немає виключень", id: "Tidak ada folder pengecualian").into(), String::new())];
    }
    let label = |list: List, v: &str| if list == List::Path { v.to_string() } else { exclusions::text(list, v) };
    let mut out: Vec<Row> = all.iter().take(SHOWN).map(|(l, v)| Row::Item(label(*l, v), t!("Удалить", "Remove", ja: "削除", pt: "Remover", zh: "移除", es: "Quitar", de: "Entfernen", fr: "Supprimer", tr: "Kaldır", tw: "移除", ko: "제거", uk: "Видалити", id: "Hapus").into(), Cmd::RemoveExclusion(*l, v.clone()))).collect();
    if all.len() > SHOWN {
        out.push(Row::Info(format!("+ {}", all.len() - SHOWN), String::new()));
    }
    out
}

/// The dangerous one of a notice, in words.
pub(super) fn of_notice(n: &Notice) -> String {
    exclusions::text(List::from_code(&n.how).unwrap_or(List::Path), &n.name)
}

/// What can be done about the one of a notice. `taken`: when Winy last took it out.
fn about(n: &Notice, taken: Option<u64>) -> Vec<Row> {
    let Some(list) = List::from_code(&n.how) else { return vec![] };
    let mut out = vec![Row::Info(why().into(), String::new())];
    if n.command == "policy" {
        out.push(Row::Info(by_policy().into(), String::new()));
    } else if taken.is_some_and(|t| t >= n.at) {
        out.push(Row::State(checked_again().into(), String::new(), Tone::Good));
        out.push(Row::Item(t!("Быстрая проверка", "Quick scan", ja: "クイック スキャン", pt: "Verificação rápida", zh: "快速扫描", es: "Examen rápido", de: "Schnellüberprüfung", fr: "Analyse rapide", tr: "Hızlı tarama", tw: "快速掃描", ko: "빠른 검사", uk: "Швидка перевірка", id: "Pindai cepat").into(), String::new(), Cmd::Defender(&["-Scan", "-ScanType", "1"]))); // what hid there is still there
        out.push(Row::Item(put_back_label(&of_notice(n)), String::new(), Cmd::ExclusionBack(list, n.name.clone())));
    } else {
        // with its name: the second click is told apart by the label
        out.push(Row::Item(format!("{}  \u{b7}  {}", check_again(), of_notice(n)), String::new(), Cmd::RemoveExclusion(list, n.name.clone())));
    }
    out
}

pub(super) fn details(n: &Notice) -> Vec<Row> {
    let taken = List::from_code(&n.how).and_then(|l| reg::get_text(TAKEN, &name(l, &n.name))?.parse().ok());
    about(n, taken.filter(|&t| !came_back(n, t, &notices::all())))
}

/// A later notice says that the same one is there again.
fn came_back(n: &Notice, taken: u64, all: &[Notice]) -> bool {
    all.iter().any(|m| m.kind == n.kind && m.how == n.how && m.name.eq_ignore_ascii_case(&n.name) && m.at > taken)
}

fn why() -> &'static str {
    t!("Так прячутся вирусы, но так делают и некоторые обычные программы", "Malware does this to stay unseen; some normal programs do it too", ja: "マルウェアが隠れるために使いますが、通常のプログラムが使うこともあります", pt: "Malware faz isso para não ser visto; alguns programas comuns também", zh: "恶意软件会这样隐藏自己，一些正常程序也会这样设置", es: "El malware lo hace para no ser visto; algunos programas normales también", de: "Schadsoftware versteckt sich so; manche normale Programme tun es auch", fr: "Les logiciels malveillants se cachent ainsi ; certains programmes normaux le font aussi", tr: "Kötü amaçlı yazılımlar böyle gizlenir; bazı normal programlar da bunu yapar", tw: "惡意軟體會這樣隱藏自己，有些正常程式也會這樣設定", ko: "악성 코드가 숨으려고 쓰지만 일반 프로그램도 쓸 때가 있습니다", uk: "Так ховаються віруси, але так роблять і деякі звичайні програми", id: "Malware melakukan ini agar tidak terlihat; beberapa program biasa juga")
}

fn check_again() -> &'static str {
    t!("Снова проверять это…", "Let Defender check it again…", ja: "再び検査の対象にする…", pt: "Voltar a verificar isto…", zh: "恢复检查…", es: "Volver a analizarlo…", de: "Wieder prüfen lassen…", fr: "Le faire vérifier à nouveau…", tr: "Yeniden denetlensin…", tw: "恢復檢查…", ko: "다시 검사하도록 하기…", uk: "Знову перевіряти це…", id: "Biarkan Defender memeriksanya lagi…")
}

fn checked_again() -> &'static str {
    t!("Defender снова это проверяет", "Defender checks it again", ja: "Defender が再び検査します", pt: "O Defender voltou a verificar isto", zh: "Defender 已恢复检查", es: "Defender vuelve a analizarlo", de: "Defender prüft es wieder", fr: "Defender le vérifie à nouveau", tr: "Defender bunu yeniden denetliyor", tw: "Defender 已恢復檢查", ko: "Defender가 다시 검사합니다", uk: "Defender знову це перевіряє", id: "Defender memeriksanya lagi")
}

fn put_back_label(what: &str) -> String {
    tf!("Вернуть: {what}", "Put back: {what}", ja: "元に戻す: {what}", pt: "Restaurar: {what}", zh: "恢复：{what}", es: "Restaurar: {what}", de: "Wiederherstellen: {what}", fr: "Rétablir : {what}", tr: "Geri al: {what}", tw: "還原：{what}", ko: "되돌리기: {what}", uk: "Повернути: {what}", id: "Kembalikan: {what}")
}

fn by_policy() -> &'static str {
    t!("Задано политикой: здесь не изменить", "Set by a policy: it cannot be changed here", ja: "ポリシーによる設定のため、ここでは変更できません", pt: "Definido por uma política: não pode ser alterado aqui", zh: "由策略设置，无法在此更改", es: "Fijado por una directiva: no se puede cambiar aquí", de: "Durch eine Richtlinie festgelegt: hier nicht änderbar", fr: "Défini par une stratégie : non modifiable ici", tr: "Bir ilkeyle ayarlanmış: buradan değiştirilemez", tw: "由原則設定，無法在此變更", ko: "정책으로 설정됨: 여기서 바꿀 수 없습니다", uk: "Задано політикою: тут не змінити", id: "Diatur oleh kebijakan: tidak bisa diubah di sini")
}

fn too_much() -> &'static str {
    t!("Не добавлено: без проверки осталось бы слишком много. Если всё же нужно — «Управление исключениями…» ниже", "Not added: that is too much to leave unchecked. If you must, use “Manage exclusions…” below", ja: "追加しませんでした: 検査されない範囲が広すぎます。必要な場合は下の「除外の管理…」から", pt: "Não adicionado: muita coisa ficaria sem verificação. Se precisar mesmo, use “Gerenciar exclusões…” abaixo", zh: "未添加：不检查的范围太大。如确有需要，请使用下方的“管理排除项…”", es: "No se añadió: quedaría demasiado sin analizar. Si de verdad lo necesitas, usa «Administrar exclusiones…» abajo", de: "Nicht hinzugefügt: zu viel bliebe ungeprüft. Wenn es sein muss: „Ausschlüsse verwalten …“ weiter unten", fr: "Non ajouté : trop de choses ne seraient plus vérifiées. Si c’est nécessaire : « Gérer les exclusions… » ci-dessous", tr: "Eklenmedi: çok fazla şey denetlenmemiş olurdu. Gerekiyorsa aşağıdaki “Dışlamaları yönet…” satırını kullanın", tw: "未新增：不檢查的範圍太大。如確有需要，請使用下方的「管理排除項目…」", ko: "추가하지 않음: 검사하지 않는 범위가 너무 큽니다. 꼭 필요하면 아래 ‘제외 관리…’를 쓰세요", uk: "Не додано: без перевірки залишилося б забагато. Якщо все ж потрібно — «Керування винятками…» нижче", id: "Tidak ditambahkan: terlalu banyak yang tidak diperiksa. Jika memang perlu, pakai “Atur pengecualian…” di bawah")
}

#[cfg(test)]
mod tests {
    use super::*;
    use winy_common::notices::Kind;

    #[test]
    fn a_dangerous_one_can_be_taken_out_and_put_back() {
        let n = Notice { at: 7, how: "process".into(), ..Notice::new(Kind::Exclusion, "powershell.exe", "") };
        let has = |v: &[Row], f: &dyn Fn(&Cmd) -> bool| v.iter().any(|r| matches!(r, Row::Item(_, _, c) if f(c)));
        let out = |c: &Cmd| matches!(c, Cmd::RemoveExclusion(List::Process, v) if v == "powershell.exe");
        let back = |c: &Cmd| matches!(c, Cmd::ExclusionBack(List::Process, v) if v == "powershell.exe");
        for before in [None, Some(6)] {
            assert!(has(&about(&n, before), &out) && !has(&about(&n, before), &back), "{before:?}: it is there, maybe again");
        }
        let after = about(&n, Some(7));
        assert!(!has(&after, &out) && has(&after, &back) && has(&after, &|c| matches!(c, Cmd::Defender(_))));
        let other = about(&Notice { name: "cmd.exe".into(), ..n.clone() }, None);
        let first = |v: &[Row]| v.iter().find_map(|r| if let Row::Item(s, _, Cmd::RemoveExclusion(..)) = r { Some(s.clone()) } else { None });
        assert!(first(&other).is_some() && first(&other) != first(&about(&n, None)), "a click on one is no click on the other");
        let later = Notice { at: 9, name: "PowerShell.exe".into(), ..n.clone() };
        assert!(came_back(&n, 8, &[n.clone(), later.clone()]) && !came_back(&n, 9, &[n.clone(), later]), "told again after it was taken out");
        assert!(!fine(r"C:\Dev\*") && !fine(r"%TMP%\x") && fine(r"C:\winy dev"));
        let policy = about(&Notice { command: "policy".into(), ..n }, None);
        assert!(!has(&policy, &out) && !has(&policy, &back));
    }

    #[test]
    fn the_page_lists_programs_too() {
        let all = vec![(List::Path, r"C:\Dev".to_string()), (List::Process, "a.exe".into())];
        let v = rows(Some(&all), true);
        assert!(matches!(&v[0], Row::Item(s, _, Cmd::RemoveExclusion(List::Path, _)) if s == r"C:\Dev"));
        assert!(matches!(&v[1], Row::Item(s, _, Cmd::RemoveExclusion(List::Process, _)) if s.contains("a.exe") && s != "a.exe"));
        assert!(matches!(rows(Some(&vec![]), true)[..], [Row::Info(..)]));
        assert!(rows(None, false).is_empty());
    }
}
