//! Switching a scheduled task off from "What starts by itself" and "What Winy noticed", and on again. What was switched off here is
//! kept in HKLM, where only an administrator can write: the elevated helper switches nothing else on.
use super::{autoruns::{self as page, Group, group, tail}, ops::dispatch_op, *};
use winy_common::{autoruns::{State, set_task, task_state}, inside::inside, reg, signature::Trust};

/// A value per task, named by its path.
const OFF: &str = r"HKLM\SOFTWARE\Winy\tasks-off";

/// Never what is Windows', Microsoft's or Winy's. The file that runs decides, a name proves nothing: below \Microsoft\ a file
/// outside the Windows folder that Microsoft did not sign can go too. A tool or a missing file is most likely Windows' own there.
pub(super) fn may(path: &str, file: &str, trust: &Trust, tool: bool, ours: bool, windir: &str) -> bool {
    if ours || group(trust, tool, ours) == Group::Microsoft {
        return false;
    }
    !inside(path, r"\Microsoft") || !tool && !inside(file, windir) && matches!(trust, Trust::Unsigned | Trust::Mismatch | Trust::Invalid | Trust::Signed(_))
}

/// In the elevated helper: everything is asked again, whoever started it may have said anything.
pub(super) fn apply(path: &str, on: bool) -> bool {
    if on {
        let ok = taken_off(path) && set_task(path, true) && reg::delete_value(OFF, path);
        reg::delete_empty_key(OFF);
        return ok;
    }
    if task_state(path) == State::Off {
        return true; // somebody else did it: there is nothing to undo here
    }
    if !page::may_switch(path) || !reg::set_dword(OFF, path, 1) {
        return false;
    }
    let ok = set_task(path, false);
    if !ok {
        reg::delete_value(OFF, path);
    }
    ok
}

/// Switched off with Winy.
pub(super) fn taken_off(path: &str) -> bool {
    reg::exists(OFF, Some(path))
}

/// The tasks switched off here that still are. One that is gone or on again is left out.
pub(super) fn list() -> Vec<String> {
    reg::values(OFF).into_iter().map(|v| v.0).filter(|p| matches!(task_state(p), State::Off | State::Hidden)).collect()
}

pub(crate) fn autorun_switch(path: String, on: bool) {
    let done = if on { again_done() } else { off_here() };
    dispatch_op(SecOp::Task(path, on), done.into(), not_changed().into());
}

/// "Switched off here (2)" with a way back for each.
pub(super) fn rows(off: &[String]) -> Vec<Row> {
    if off.is_empty() {
        return vec![];
    }
    let mut out = vec![Row::Header(format!("{} ({})", off_here(), off.len())), Row::Info(still_running().into(), String::new())];
    out.extend(off.iter().map(|p| Row::Item(tail(p, 48), again().into(), Cmd::AutorunSwitch(p.clone(), true))));
    out
}

/// For a notice about the task `path`. The name is part of the label: the second click is told apart by it.
pub(super) fn rows_of_one(path: &str) -> Vec<Row> {
    if taken_off(path) {
        return vec![Row::State(off_here().into(), String::new(), Tone::Good), Row::Info(still_running().into(), String::new()), Row::Item(format!("{}  \u{b7}  {}", again(), tail(path, 40)), String::new(), Cmd::AutorunSwitch(path.into(), true))];
    }
    vec![Row::Item(format!("{}  \u{b7}  {}", label(), tail(path, 40)), String::new(), Cmd::AutorunSwitch(path.into(), false))]
}

pub(super) fn label() -> &'static str {
    t!("Отключить", "Switch off", ja: "無効にする", pt: "Desativar", zh: "禁用", es: "Desactivar", de: "Ausschalten", fr: "Désactiver", tr: "Kapat", tw: "停用", ko: "끄기", uk: "Вимкнути", id: "Matikan")
}

fn again() -> &'static str {
    t!("Включить снова", "Switch on again", ja: "再び有効にする", pt: "Ativar de novo", zh: "重新启用", es: "Volver a activar", de: "Wieder einschalten", fr: "Réactiver", tr: "Yeniden aç", tw: "重新啟用", ko: "다시 켜기", uk: "Увімкнути знову", id: "Nyalakan lagi")
}

fn off_here() -> &'static str {
    t!("Отключено здесь", "Switched off here", ja: "ここで無効にしました", pt: "Desativado aqui", zh: "已在此处禁用", es: "Desactivado aquí", de: "Hier ausgeschaltet", fr: "Désactivé ici", tr: "Buradan kapatıldı", tw: "已在此停用", ko: "여기서 끔", uk: "Вимкнено тут", id: "Dimatikan di sini")
}

/// Stays on the page: a message is gone after some seconds, and the program goes on.
fn still_running() -> &'static str {
    t!("То, что уже запущено, работает, пока вы его не завершите или не перезагрузите ПК", "What is already running goes on until you end it or restart the PC", ja: "すでに実行中のものは、終了するか PC を再起動するまで動き続けます", pt: "O que já está em execução continua até você encerrar ou reiniciar o PC", zh: "已在运行的程序会继续运行，直到您结束它或重启电脑", es: "Lo que ya está en marcha sigue hasta que lo cierres o reinicies el PC", de: "Was schon läuft, läuft weiter, bis Sie es beenden oder den PC neu starten", fr: "Ce qui est déjà lancé continue jusqu’à ce que vous l’arrêtiez ou redémarriez le PC", tr: "Şu anda çalışanlar, siz kapatana veya bilgisayarı yeniden başlatana kadar çalışır", tw: "已在執行的程式會繼續執行，直到您結束它或重新啟動電腦", ko: "이미 실행 중인 것은 직접 끝내거나 PC를 다시 시작할 때까지 계속 실행됩니다", uk: "Те, що вже запущено, працює, доки ви його не завершите або не перезавантажите ПК", id: "Yang sudah berjalan tetap berjalan sampai Anda menghentikannya atau memulai ulang PC")
}

fn again_done() -> &'static str {
    t!("Снова включено", "Switched on again", ja: "再び有効にしました", pt: "Ativado de novo", zh: "已重新启用", es: "Activado de nuevo", de: "Wieder eingeschaltet", fr: "Réactivé", tr: "Yeniden açıldı", tw: "已重新啟用", ko: "다시 켰습니다", uk: "Знову ввімкнено", id: "Sudah dinyalakan lagi")
}

fn not_changed() -> &'static str {
    t!("Ничего не изменено: задачи нет, она часть Windows или Winy, либо Windows не разрешает", "Nothing changed: the task is gone, is part of Windows or Winy, or Windows does not allow it", ja: "変更されていません。タスクがないか、Windows または Winy の一部か、Windows が許可していません", pt: "Nada mudou: a tarefa não existe mais, faz parte do Windows ou do Winy, ou o Windows não permite", zh: "未做更改：任务已不存在、属于 Windows 或 Winy，或 Windows 不允许", es: "No cambió nada: la tarea ya no existe, es parte de Windows o de Winy, o Windows no lo permite", de: "Nichts geändert: Die Aufgabe gibt es nicht mehr, sie gehört zu Windows oder Winy, oder Windows lässt es nicht zu", fr: "Rien n’a changé : la tâche n’existe plus, fait partie de Windows ou de Winy, ou Windows ne le permet pas", tr: "Hiçbir şey değişmedi: görev artık yok, Windows’un veya Winy’nin parçası ya da Windows izin vermiyor", tw: "未變更：工作已不存在、屬於 Windows 或 Winy，或 Windows 不允許", ko: "변경되지 않음: 작업이 없거나 Windows 또는 Winy의 일부이거나 Windows에서 허용하지 않습니다", uk: "Нічого не змінено: завдання немає, воно частина Windows або Winy, або Windows не дозволяє", id: "Tidak ada yang diubah: tugasnya sudah tidak ada, bagian dari Windows atau Winy, atau Windows tidak mengizinkan")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_windows_or_winys_stays() {
        let ask = |path: &str, file: &str, trust: Trust, tool, ours| may(path, file, &trust, tool, ours, r"C:\Windows");
        let by = |n: &str| Trust::Signed(n.into());
        let roaming = r"C:\Users\u\AppData\Roaming\Up\up.exe";
        for (path, trust, tool) in [(r"\Up", Trust::Mismatch, false), (r"\Up", Trust::Invalid, false), (r"\V\Up", Trust::Unsigned, false), (r"\Up", by("Vendor Inc"), false), (r"\Up", Trust::Missing, false), (r"\Microsoft\Windows\X", Trust::Mismatch, false), (r"\MicrosoftEdge2", Trust::Unsigned, false)] {
            assert!(ask(path, roaming, trust.clone(), tool, false), "{path} {trust:?}");
        }
        assert!(ask(r"\Up", r"C:\Windows\System32\cmd.exe", by("Microsoft Windows"), true, false), "cmd.exe is Microsoft's, its command is not");
        assert!(ask(r"\Microsoft\X", r"C:\Windows2\x.exe", Trust::Unsigned, false, false));
        for (path, file, trust, tool, ours) in [
            (r"\X", r"C:\Windows\System32\defrag.exe", by("Microsoft Windows"), false, false),
            (r"\OneDrive", roaming, by("Microsoft Corporation"), false, false),
            (r"\Winy-update", r"C:\Program Files\Winy\a.exe", Trust::Unsigned, false, true),
            (r"\Winy-update", r"C:\Program Files\Winy\a.exe", Trust::Missing, false, true),
            (r"\Microsoft\Windows\SMB\X", r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", by("Microsoft Windows"), true, false),
            (r"\microsoft\Windows\X", roaming, Trust::Missing, false, false),
            (r"\Microsoft\Windows\X", roaming, Trust::Unknown, false, false),
            (r"\Microsoft\Windows\X", r"C:\Windows\System32\x.exe", Trust::Unsigned, false, false),
        ] {
            assert!(!ask(path, file, trust.clone(), tool, ours), "{path} {trust:?}");
        }
    }
}
