//! Why an install or an update failed, in words that help: what most likely stood in the way and what to do. Judged by the error's number or
//! by the step, never by its text, which Windows writes in its own language.
use crate::t;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cause {
    /// A security program took the file away or refused the change.
    Guarded,
    /// A rule of the PC does not let the program run: Smart App Control, AppLocker, a company.
    Rule,
    InUse,
    DiskFull,
    Unknown,
}

/// What `put::staged` writes behind its message.
const GONE: &str = "[file gone]";

pub fn cause(error: &str) -> Cause {
    let number = |list: &[u32]| list.iter().any(|n| error.contains(&format!("(os error {n})")));
    if number(&[1260, 4551, 577]) {
        Cause::Rule
    } else if number(&[112, 39]) {
        Cause::DiskFull
    } else if number(&[32, 33, 1224]) {
        Cause::InUse
    } else if number(&[5, 225, 226]) || error.contains(GONE) || (error.contains("reg add ") && error.contains("Image File Execution Options")) {
        Cause::Guarded // the installer is an administrator: Windows itself allows all of this
    } else {
        Cause::Unknown
    }
}

/// The cause as one word of a command line, and back.
pub fn cause_word(c: Cause) -> &'static str {
    match c {
        Cause::Guarded => "guarded",
        Cause::Rule => "rule",
        Cause::InUse => "in-use",
        Cause::DiskFull => "disk-full",
        Cause::Unknown => "unknown",
    }
}

pub fn cause_named(word: &str) -> Cause {
    [Cause::Guarded, Cause::Rule, Cause::InUse, Cause::DiskFull].into_iter().find(|&c| cause_word(c) == word).unwrap_or(Cause::Unknown)
}

pub fn why(c: Cause) -> &'static str {
    match c {
        Cause::Guarded => t!("Скорее всего, это остановил антивирус. Посмотрите его журнал (в Windows: Безопасность Windows > Журнал защиты), разрешите Winy, если скачали её с n0z0/winy, и повторите.", "Most likely an antivirus stopped it. Look at its history (in Windows: Windows Security > Protection history), allow Winy if you got it from n0z0/winy, and try again.", ja: "ウイルス対策ソフトが止めた可能性が高いです。その履歴 (Windows セキュリティ > 保護の履歴) を確認し、n0z0/winy から入手した Winy であれば許可して、もう一度お試しください。", pt: "Provavelmente um antivírus bloqueou. Veja o histórico dele (no Windows: Segurança do Windows > Histórico de proteção), permita a Winy se a baixou de n0z0/winy e tente de novo.", zh: "很可能被杀毒软件阻止。请查看其记录（Windows 安全中心 > 保护历史记录），如果 Winy 来自 n0z0/winy，请允许它并重试。", es: "Lo más probable es que un antivirus lo detuviera. Mira su historial (en Windows: Seguridad de Windows > Historial de protección), permite Winy si lo descargaste de n0z0/winy y vuelve a intentarlo.", de: "Wahrscheinlich hat ein Virenschutz es verhindert. Sehen Sie in dessen Verlauf nach (Windows-Sicherheit > Schutzverlauf), lassen Sie Winy zu, wenn es von n0z0/winy stammt, und versuchen Sie es erneut.", fr: "Un antivirus l’a probablement bloqué. Consultez son historique (Sécurité Windows > Historique de protection), autorisez Winy s’il vient de n0z0/winy, puis réessayez.", tr: "Büyük olasılıkla bir antivirüs engelledi. Geçmişine bakın (Windows Güvenliği > Koruma geçmişi), Winy'yi n0z0/winy'den indirdiyseniz izin verin ve yeniden deneyin.", tw: "很可能被防毒軟體阻止。請查看其記錄（Windows 安全性 > 保護歷程記錄），如果 Winy 來自 n0z0/winy，請允許它並重試。", ko: "백신이 막았을 가능성이 큽니다. 기록(Windows 보안 > 보호 기록)을 확인하고, n0z0/winy에서 받은 Winy라면 허용한 뒤 다시 시도하세요.", uk: "Найімовірніше, це зупинив антивірус. Перегляньте його журнал (Безпека Windows > Журнал захисту), дозвольте Winy, якщо завантажили її з n0z0/winy, і повторіть.", id: "Kemungkinan besar dihentikan antivirus. Lihat riwayatnya (di Windows: Windows Security > Protection history), izinkan Winy kalau Anda mengunduhnya dari n0z0/winy, lalu coba lagi."),
        Cause::Rule => t!("Правило этого компьютера не даёт запустить программу: интеллектуальное управление приложениями или правило организации. На рабочем компьютере спросите администратора.", "A rule of this PC does not let the program run: Smart App Control, or a rule of a company. On an office PC ask its administrator.", ja: "この PC の規則がプログラムの実行を許可していません (スマート アプリ コントロール、または組織の規則)。会社の PC では管理者に確認してください。", pt: "Uma regra deste PC não deixa o programa rodar: Controle Inteligente de Aplicativos ou regra de uma empresa. Em um PC do trabalho, fale com o administrador.", zh: "此电脑的规则不允许运行该程序：智能应用控制或公司规则。办公电脑请联系管理员。", es: "Una regla de este PC no deja ejecutar el programa: Control inteligente de aplicaciones o una regla de empresa. En un PC de trabajo, consulta al administrador.", de: "Eine Regel dieses PCs lässt das Programm nicht zu: Smart App Control oder eine Firmenregel. Fragen Sie bei einem Arbeits-PC den Administrator.", fr: "Une règle de ce PC empêche le programme de s’exécuter : Contrôle intelligent des applications ou règle d’entreprise. Sur un PC professionnel, demandez à l’administrateur.", tr: "Bu bilgisayarın bir kuralı programın çalışmasına izin vermiyor: Akıllı Uygulama Denetimi veya şirket kuralı. İş bilgisayarında yöneticinize sorun.", tw: "此電腦的規則不允許執行該程式：智慧型應用程式控制或公司規則。辦公電腦請洽管理員。", ko: "이 PC의 규칙이 프로그램 실행을 막습니다(스마트 앱 컨트롤 또는 회사 규칙). 업무용 PC라면 관리자에게 문의하세요.", uk: "Правило цього комп’ютера не дає запустити програму: розумне керування програмами або правило компанії. На робочому комп’ютері зверніться до адміністратора.", id: "Aturan laptop ini tidak mengizinkan programnya berjalan: Smart App Control atau aturan kantor. Untuk laptop kantor, tanyakan ke adminnya."),
        Cause::InUse => t!("Файл занят другой программой. Перезагрузите компьютер и повторите.", "Another program is using the file. Restart the PC and try again.", ja: "別のプログラムがファイルを使用しています。PC を再起動して、もう一度お試しください。", pt: "Outro programa está usando o arquivo. Reinicie o PC e tente de novo.", zh: "文件正被其他程序使用。请重启电脑后重试。", es: "Otro programa está usando el archivo. Reinicia el PC y vuelve a intentarlo.", de: "Ein anderes Programm verwendet die Datei. Starten Sie den PC neu und versuchen Sie es erneut.", fr: "Un autre programme utilise le fichier. Redémarrez le PC et réessayez.", tr: "Dosyayı başka bir program kullanıyor. Bilgisayarı yeniden başlatıp tekrar deneyin.", tw: "檔案正由其他程式使用。請重新啟動電腦後再試。", ko: "다른 프로그램이 파일을 사용 중입니다. PC를 다시 시작한 뒤 다시 시도하세요.", uk: "Файл використовує інша програма. Перезавантажте комп’ютер і повторіть.", id: "Berkasnya sedang dipakai program lain. Mulai ulang laptop, lalu coba lagi."),
        Cause::DiskFull => t!("На диске нет места. Освободите место и повторите.", "The drive is full. Free some space and try again.", ja: "ドライブの空き容量がありません。空きを作って、もう一度お試しください。", pt: "O disco está cheio. Libere espaço e tente de novo.", zh: "磁盘已满。请释放空间后重试。", es: "El disco está lleno. Libera espacio y vuelve a intentarlo.", de: "Das Laufwerk ist voll. Schaffen Sie Platz und versuchen Sie es erneut.", fr: "Le disque est plein. Libérez de l’espace et réessayez.", tr: "Disk dolu. Yer açıp yeniden deneyin.", tw: "磁碟已滿。請釋放空間後再試。", ko: "디스크가 가득 찼습니다. 공간을 확보한 뒤 다시 시도하세요.", uk: "Диск заповнено. Звільніть місце й повторіть.", id: "Penyimpanannya penuh. Kosongkan sedikit, lalu coba lagi."),
        Cause::Unknown => t!("Причина пока неизвестна. Попробуйте ещё раз; если не поможет, скопируйте отчёт и отправьте его разработчикам Winy.", "Winy does not know the reason. Try again; if that does not help, copy the report and send it to the people who make Winy.", ja: "原因は不明です。もう一度お試しください。解決しない場合は、レポートをコピーして Winy の開発者に送ってください。", pt: "A Winy não sabe o motivo. Tente de novo; se não resolver, copie o relatório e envie a quem faz a Winy.", zh: "原因未知。请重试；如果仍然失败，请复制报告并发送给 Winy 的开发者。", es: "Winy no conoce el motivo. Inténtalo de nuevo; si no funciona, copia el informe y envíalo a quienes hacen Winy.", de: "Winy kennt den Grund nicht. Versuchen Sie es erneut; hilft das nicht, kopieren Sie den Bericht und senden ihn an die Entwickler von Winy.", fr: "Winy ne connaît pas la raison. Réessayez ; si cela ne suffit pas, copiez le rapport et envoyez-le aux développeurs de Winy.", tr: "Winy nedenini bilmiyor. Yeniden deneyin; işe yaramazsa raporu kopyalayıp Winy geliştiricilerine gönderin.", tw: "原因不明。請重試；若仍失敗，請複製報告並傳送給 Winy 的開發者。", ko: "원인을 알 수 없습니다. 다시 시도하고, 그래도 안 되면 보고서를 복사해 Winy 개발자에게 보내세요.", uk: "Winy не знає причини. Спробуйте ще раз; якщо не допоможе, скопіюйте звіт і надішліть розробникам Winy.", id: "Penyebabnya belum diketahui. Coba lagi. Kalau tetap gagal, salin laporannya dan kirim ke pembuat Winy."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cause_is_known_by_number_or_step_in_any_language() {
        for (e, is) in [
            (r"C:\Program Files\plugin-launcher-tmp-1\winy-search.exe: Операция не завершена (os error 225)", Cause::Guarded),
            (r"C:\Program Files\wintools\wintools.exe: Akses ditolak. (os error 5)", Cause::Guarded),
            ("wintools.exe: der Virenschutz [file gone]", Cause::Guarded),
            (r"reg add HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\notepad.exe /v Debugger: ERROR: Akses ditolak.", Cause::Guarded),
            ("winy-search.exe: (os error 4551)", Cause::Rule), ("x: (os error 1260)", Cause::Rule), ("x: (os error 32)", Cause::InUse), ("x: (os error 112)", Cause::DiskFull),
            ("no fixed NTFS drives found", Cause::Unknown), ("x (os error 55)", Cause::Unknown), ("", Cause::Unknown),
        ] {
            assert_eq!(cause(e), is, "{e}");
        }
    }

    #[test]
    fn every_cause_has_words_of_its_own() {
        let all = [Cause::Guarded, Cause::Rule, Cause::InUse, Cause::DiskFull, Cause::Unknown].map(why);
        for c in [Cause::Guarded, Cause::Rule, Cause::InUse, Cause::DiskFull, Cause::Unknown] {
            assert_eq!(cause_named(cause_word(c)), c);
        }
        assert!(all.iter().enumerate().all(|(i, a)| !a.is_empty() && !all[i + 1..].contains(a)));
    }
}
