//! The clipboard while another program holds it.
use windows::{core::*, Win32::{Foundation::*, System::DataExchange::GetOpenClipboardWindow, UI::WindowsAndMessaging::*}};
use winy_common::tf;

/// Another program can have the clipboard open just now: one that looks at every copy does so at this very moment. Waits for a second,
/// since a quarter of one was not enough on a slow PC.
pub(super) fn patiently<T>(what: impl Fn() -> Result<T>) -> Result<T> {
    const PM_QS_SENDMESSAGE: u32 = 0x40 << 16;
    let mut n = 1;
    loop {
        match what() {
            Err(e) if taken(&e) && n < 40 => n += 1,
            r => return r,
        }
        // that program may be asking this thread for the files: without an answer it would not let go
        let _ = unsafe { PeekMessageW(&mut MSG::default(), None, 0, 0, PEEK_MESSAGE_REMOVE_TYPE(PM_NOREMOVE.0 | PM_QS_SENDMESSAGE)) };
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}

fn taken(e: &Error) -> bool { matches!(e.code(), CLIPBRD_E_CANT_OPEN | E_ACCESSDENIED) }

/// What to say when nothing came onto the clipboard: Windows' own words ("OpenClipboard Failed") help nobody.
pub(super) fn why_not(e: Error) -> String {
    if !taken(&e) { return e.message(); }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetOpenClipboardWindow().unwrap_or_default(), Some(&mut pid)) };
    let who = winy_common::proc::exe_name(pid).map(|n| format!(" ({n})")).unwrap_or_default();
    tf!("Буфер обмена сейчас занят другой программой{}. Повторите.", "Another program is using the clipboard right now{}. Try again.", ja: "別のプログラムがクリップボードを使用しています{}。もう一度お試しください。", pt: "Outro programa está usando a área de transferência agora{}. Tente novamente.", zh: "另一个程序正在使用剪贴板{}。请重试。", cs: "Schránku právě používá jiný program{}. Zkuste to znovu.", es: "Otro programa está usando el portapapeles ahora{}. Inténtalo de nuevo.", de: "Ein anderes Programm verwendet gerade die Zwischenablage{}. Versuchen Sie es noch einmal.", fr: "Un autre programme utilise le presse-papiers en ce moment{}. Réessayez.", tr: "Pano şu anda başka bir program tarafından kullanılıyor{}. Yeniden deneyin.", tw: "另一個程式正在使用剪貼簿{}。請再試一次。", ko: "다른 프로그램이 클립보드를 사용하고 있습니다{}. 다시 시도하세요.", uk: "Буфер обміну зараз зайнятий іншою програмою{}. Спробуйте ще раз.", id: "Papan klip sedang dipakai program lain{}. Coba lagi.", who)
}
