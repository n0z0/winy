//! What did not work, over the done page and without being asked: each component that failed, most likely why, what to do, and the
//! error itself. "Try again" runs only these. A click on a component that says "Failed" brings it back.
use super::*;
use winy_common::install::{Cause, cause, why};

const ID_AGAIN: usize = 24;
const ID_REPORT: usize = 25;
const ID_HIDE: usize = 26;

const ITEM_H: f32 = 108.0;
const GUARD_H: f32 = 24.0;
/// More than these are only counted; the report has all of them.
const SHOWN: usize = 4;

thread_local! {
    static OPEN: Cell<bool> = const { Cell::new(false) };
    static COPIED: Cell<bool> = const { Cell::new(false) };
}

/// (plugin, install?, error)
fn list() -> Vec<(usize, bool, String)> {
    RESULTS.lock().unwrap().iter().filter_map(|(i, install, e)| Some((*i, *install, e.clone()?))).collect()
}

pub(crate) fn open() -> bool {
    OPEN.get()
}

/// The job is over, or a component that failed was clicked.
pub(crate) fn show() {
    OPEN.set(!list().is_empty());
    COPIED.set(false);
}

/// The line that names the antivirus, when one may be the reason and Windows knows it.
fn guard() -> Option<String> {
    let names = antivirus();
    (!names.is_empty() && list().iter().any(|(_, _, e)| cause(e) == Cause::Guarded)).then(|| tf!("Антивирус на этом компьютере: {names}", "Antivirus on this PC: {names}", ja: "この PC のウイルス対策ソフト: {names}", pt: "Antivírus neste PC: {names}", zh: "此电脑上的杀毒软件：{names}", es: "Antivirus de este PC: {names}", de: "Virenschutz auf diesem PC: {names}", fr: "Antivirus de ce PC : {names}", tr: "Bu bilgisayardaki antivirüs: {names}", tw: "此電腦上的防毒軟體：{names}", ko: "이 PC의 백신: {names}", uk: "Антивірус на цьому комп’ютері: {names}", id: "Antivirus di laptop ini: {names}"))
}

fn card() -> Box4 {
    panel_boxes(WIN_W, 126.0 + list().len().min(SHOWN) as f32 * ITEM_H + if guard().is_some() { GUARD_H } else { 0.0 }).0
}

/// "Copy the report", "Close", "Try again", from left to right.
fn buttons() -> [(usize, Box4); 3] {
    let d = card();
    let at = |r: f32, w: f32| [d[2] - r - w, d[3] - 20.0 - BTN_H, d[2] - r, d[3] - 20.0];
    [(ID_REPORT, at(346.0, 190.0)), (ID_HIDE, at(186.0, 150.0)), (ID_AGAIN, at(24.0, 152.0))]
}

pub(crate) fn hit(inside: impl Fn(Box4) -> bool) -> Option<usize> {
    buttons().into_iter().find(|b| inside(b.1)).map(|b| b.0)
}

pub(crate) unsafe fn click(hwnd: HWND, id: usize) {
    match id {
        ID_AGAIN => {
            let (h, steps) = (hwnd as isize, list().into_iter().map(|(i, install, _)| (i, install)).collect());
            OPEN.set(false);
            return start(hwnd, STARTING, move || apply_steps(h, steps, false));
        }
        ID_REPORT => {
            details::copy_report(hwnd);
            COPIED.set(true);
        }
        ID_HIDE => {
            OPEN.set(false);
            HOVER.set(None);
        }
        _ => {}
    }
    InvalidateRect(hwnd, null(), 0);
}

pub(crate) unsafe fn paint(ui: &Ui, hover: Option<usize>) {
    let (all, d) = (list(), card());
    ui.shape([0.0, 0.0, WIN_W, WIN_H + 1.0], 0.0, argb(0, 160));
    ui.round(d, 4.0, PANEL, BORDER);
    ui.shape([d[0], d[1], d[2], d[1] + 3.0], 0.0, argb(BAD, 255));
    let line = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;
    let (l, r) = (d[0] + 24.0, d[2] - 24.0);
    let n = all.len();
    let title = tf!("Не получилось: {n}", "This did not work: {n}", ja: "失敗した項目: {n}", pt: "Não funcionou: {n}", zh: "未成功：{n} 项", es: "No funcionó: {n}", de: "Das hat nicht geklappt: {n}", fr: "Échecs : {n}", tr: "Yapılamadı: {n}", tw: "未成功：{n} 項", ko: "실패한 항목: {n}", uk: "Не вдалося: {n}", id: "Belum berhasil: {n}");
    ui.text(&title, [l, d[1] + 14.0, r, d[1] + 42.0], 16.0, 600, TEXT, line);
    let mut top = d[1] + 50.0;
    if let Some(text) = guard() {
        ui.text(&text, [l, top - 6.0, r, top + 14.0], 13.0, 600, LIT, line);
        top += GUARD_H;
    }
    for (k, (i, _, e)) in all.iter().take(SHOWN).enumerate() {
        let t = top + k as f32 * ITEM_H;
        ui.text(PLUGINS[*i].title.get(), [l, t, r, t + 20.0], 14.0, 600, TEXT, line);
        ui.text(why(cause(e)), [l, t + 21.0, r, t + 73.0], 12.5, 400, SOFT, DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS);
        ui.text_in(&e.split_whitespace().collect::<Vec<_>>().join(" "), [l, t + 75.0, r, t + 101.0], 10.0, 400, DIM, DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS, "Consolas");
    }
    for (id, b) in buttons() {
        let (label, kind) = match id {
            ID_AGAIN => (t!("Повторить", "Try again", ja: "もう一度", pt: "Tentar de novo", zh: "重试", es: "Reintentar", de: "Erneut versuchen", fr: "Réessayer", tr: "Yeniden dene", tw: "重試", ko: "다시 시도", uk: "Повторити", id: "Coba lagi"), 0),
            ID_REPORT if COPIED.get() => (t!("Скопировано", "Copied", ja: "コピーしました", pt: "Copiado", zh: "已复制", es: "Copiado", de: "Kopiert", fr: "Copié", tr: "Kopyalandı", tw: "已複製", ko: "복사됨", uk: "Скопійовано", id: "Tersalin"), 1),
            ID_REPORT => (t!("Скопировать отчёт", "Copy the report", ja: "レポートをコピー", pt: "Copiar o relatório", zh: "复制报告", es: "Copiar el informe", de: "Bericht kopieren", fr: "Copier le rapport", tr: "Raporu kopyala", tw: "複製報告", ko: "보고서 복사", uk: "Скопіювати звіт", id: "Salin laporan"), 1),
            _ => (t!("Закрыть", "Close", ja: "閉じる", pt: "Fechar", zh: "关闭", es: "Cerrar", de: "Schließen", fr: "Fermer", tr: "Kapat", tw: "關閉", ko: "닫기", uk: "Закрити", id: "Tutup"), 1),
        };
        button(ui, b, label, kind, hover == Some(id));
    }
}
