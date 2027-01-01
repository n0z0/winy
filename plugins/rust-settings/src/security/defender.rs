//! Defender state/threat polling, toggle actions, and restore commands.

use super::ops::{
    dispatch_op, hvci_needs_restart, is_defender_uri, is_hvci_running_services, quote_win_arg,
};
use super::status::{
    cfa_on, edge_pua_on, edge_smartscreen_on, fw_domain, fw_private, fw_public, hvci_on,
    hvci_running, pua_on, smartscreen_on,
};
use super::wmi::{wmi_bool, wmi_connect_ns, wmi_first, wmi_i32_list, wmi_is_null, wmi_str, wmi_u8};
use super::*;
use std::sync::atomic::Ordering::SeqCst;

pub(super) fn read_defender() {
    if DEF_READING.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let mut st = DefState::default();
        if let Some(svc) = wmi_connect_ns(DEFENDER_NS) {
            if let Some(cs) = wmi_first(&svc, "SELECT IsTamperProtected, RealTimeProtectionEnabled, BehaviorMonitorEnabled, IoavProtectionEnabled, AntivirusSignatureVersion, AntivirusEnabled, FullScanEndTime FROM MSFT_MpComputerStatus") {
                st.available = true;
                st.tamper = wmi_bool(&cs, "IsTamperProtected").unwrap_or(false);
                st.realtime = wmi_bool(&cs, "RealTimeProtectionEnabled");
                st.behavior = wmi_bool(&cs, "BehaviorMonitorEnabled");
                st.ioav = wmi_bool(&cs, "IoavProtectionEnabled");
                st.version = wmi_str(&cs, "AntivirusSignatureVersion");
                // with another antivirus in charge Defender's own dates say nothing
                if wmi_bool(&cs, "AntivirusEnabled") == Some(true) {
                    st.full = if wmi_is_null(&cs, "FullScanEndTime") { history::Full::Never } else { wmi_str(&cs, "FullScanEndTime").map_or(history::Full::Unknown, |d| history::full_scan(&d)) };
                }
            }
            if let Some(pr) = wmi_first(&svc, "SELECT DisableRealtimeMonitoring, DisableBehaviorMonitoring, DisableIOAVProtection, DisableScriptScanning, MAPSReporting, SubmitSamplesConsent, PUAProtection, EnableControlledFolderAccess, ExclusionPath, ExclusionProcess, ExclusionExtension FROM MSFT_MpPreference") {
                st.available = true;
                if st.realtime.is_none() { st.realtime = wmi_bool(&pr, "DisableRealtimeMonitoring").map(|off| !off); }
                if st.behavior.is_none() { st.behavior = wmi_bool(&pr, "DisableBehaviorMonitoring").map(|off| !off); }
                if st.ioav.is_none() { st.ioav = wmi_bool(&pr, "DisableIOAVProtection").map(|off| !off); }
                st.script = wmi_bool(&pr, "DisableScriptScanning").map(|off| !off);
                st.maps = wmi_u8(&pr, "MAPSReporting");
                st.samples = wmi_u8(&pr, "SubmitSamplesConsent");
                st.pua = wmi_u8(&pr, "PUAProtection");
                st.cfa = wmi_u8(&pr, "EnableControlledFolderAccess");
                st.exclusions = exclusions::read(&pr);
            }
        }
        // Read live running HVCI state once (does not change until reboot).
        let _ = HVCI_RUNNING.get_or_init(|| {
            let dg = wmi_connect_ns(DEVICE_GUARD_NS)?;
            let obj = wmi_first(&dg, "SELECT SecurityServicesRunning FROM Win32_DeviceGuard")?;
            wmi_i32_list(&obj, "SecurityServicesRunning").map(|list| is_hvci_running_services(&list))
        });
        *DEF.lock().unwrap() = Some(st);
        DEF_READING.store(false, SeqCst);
        ping();
    });
}

pub(super) fn def_snapshot() -> Option<DefState> {
    DEF.lock().unwrap().clone()
}

pub(crate) fn open_uri(hwnd: HWND, uri: &str) {
    if !is_defender_uri(uri) {
        return;
    }
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    unsafe { ShellExecuteW(hwnd, wide("open").as_ptr(), wide(uri).as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

pub(super) fn blocked_text() -> String {
    t!("Заблокировано политикой или защитой от подделки", "Blocked by policy or Tamper Protection", ja: "ポリシーまたは改ざん防止でブロックされました", pt: "Bloqueado por política ou proteção contra violação", zh: "被策略或篡改防护阻止", es: "Bloqueado por directiva o protección contra alteraciones", de: "Durch Richtlinie oder Manipulationsschutz blockiert", fr: "Bloqué par une stratégie ou la protection contre les falsifications", tr: "İlke veya kurcalama koruması tarafından engellendi", tw: "已遭原則或竄改防護封鎖", ko: "정책 또는 변조 방지로 차단됨", uk: "Заблоковано політикою або захистом від підробки", id: "Diblokir oleh kebijakan atau Perlindungan Perusakan").into()
}

pub(crate) fn toggle(op: Op) {
    let applied = t!("Применено", "Applied", ja: "適用しました", pt: "Aplicado", zh: "已应用", es: "Aplicado", de: "Übernommen", fr: "Appliqué", tr: "Uygulandı", tw: "已套用", ko: "적용됨", uk: "Застосовано", id: "Diterapkan").to_string();
    match op {
        Op::FwDomain => if let Some(on) = fw_domain() { dispatch_op(SecOp::Firewall { profile: 1, on: !on }, applied, blocked_text()); },
        Op::FwPrivate => if let Some(on) = fw_private() { dispatch_op(SecOp::Firewall { profile: 2, on: !on }, applied, blocked_text()); },
        Op::FwPublic => if let Some(on) = fw_public() { dispatch_op(SecOp::Firewall { profile: 4, on: !on }, applied, blocked_text()); },
        Op::SmartScreen => {
            if sys::dword(HKEY_LOCAL_MACHINE, SYSTEM_POL, "EnableSmartScreen") == Some(0) {
                note(blocked_text());
            } else if let Some(on) = smartscreen_on() {
                dispatch_op(SecOp::SmartScreen(!on), applied, blocked_text());
            }
        }
        Op::Pua => if let Some(on) = pua_on() { dispatch_op(SecOp::MpU8 { prop: "PUAProtection", value: u8::from(!on) }, applied, blocked_text()); },
        Op::Cfa => if let Some(on) = cfa_on() { dispatch_op(SecOp::MpU8 { prop: "EnableControlledFolderAccess", value: u8::from(!on) }, applied, blocked_text()); },
        Op::MemoryIntegrity => {
            if let Some(on) = hvci_on() {
                let target = !on;
                // Windows' own page looks for drivers that would not load afterwards; writing the value here would skip that
                if target && hvci_running() != Some(true) {
                    open_uri(null_mut(), "windowsdefender://coreisolation/");
                    note(t!("Включите там: Windows проверит, совместимы ли драйверы", "Turn it on there: Windows checks that your drivers are compatible", ja: "そこでオンにしてください。Windows がドライバーの互換性を確認します", pt: "Ative-a lá: o Windows verifica se os drivers são compatíveis", zh: "请在那里开启：Windows 会检查驱动程序是否兼容", es: "Actívala allí: Windows comprueba que los controladores sean compatibles", de: "Dort einschalten: Windows prüft, ob die Treiber kompatibel sind", fr: "Activez-la là : Windows vérifie la compatibilité des pilotes", tr: "Orada açın: Windows sürücülerin uyumlu olduğunu denetler", tw: "請在那裡開啟：Windows 會檢查驅動程式是否相容", ko: "거기에서 켜세요. Windows가 드라이버 호환성을 확인합니다", uk: "Увімкніть там: Windows перевірить сумісність драйверів", id: "Aktifkan di sana: Windows memeriksa apakah driver Anda cocok").into());
                    return;
                }
                let msg = if hvci_needs_restart(Some(target), hvci_running()) {
                    t!("Применено — требуется перезагрузка", "Applied — restart required", ja: "適用しました — 再起動が必要です", pt: "Aplicado — reinicialização necessária", zh: "已应用 — 需要重启", es: "Aplicado — es necesario reiniciar", de: "Übernommen — Neustart erforderlich", fr: "Appliqué — redémarrage requis", tr: "Uygulandı — yeniden başlatma gerekiyor", tw: "已套用 — 需要重新啟動", ko: "적용됨 — 다시 시작 필요", uk: "Застосовано — потрібне перезавантаження", id: "Diterapkan, perlu mulai ulang").into()
                } else {
                    t!("Применено — перезагрузка не требуется", "Applied — no restart needed", ja: "適用しました — 再起動は不要です", pt: "Aplicado — não precisa reiniciar", zh: "已应用 — 无需重启", es: "Aplicado — no es necesario reiniciar", de: "Übernommen — kein Neustart nötig", fr: "Appliqué — aucun redémarrage requis", tr: "Uygulandı — yeniden başlatma gerekmiyor", tw: "已套用 — 無需重新啟動", ko: "적용됨 — 다시 시작 불필요", uk: "Застосовано — перезавантаження не потрібне", id: "Diterapkan, tidak perlu mulai ulang").into()
                };
                dispatch_op(SecOp::MemoryIntegrity(target), msg, blocked_text());
            }
        }
        Op::EdgeSmartScreen => {
            if sys::dword(HKEY_LOCAL_MACHINE, EDGE_POL, "SmartScreenEnabled").is_some() {
                note(blocked_text());
            } else if let Some(on) = edge_smartscreen_on() {
                let ok = sys::set_hkcu_dword(EDGE_SMARTSCREEN_KEY, "", u32::from(!on));
                note(if ok { applied } else { blocked_text() });
            }
        }
        Op::EdgePua => {
            if sys::dword(HKEY_LOCAL_MACHINE, EDGE_POL, "SmartScreenPuaEnabled").is_some() {
                note(blocked_text());
            } else if let Some(on) = edge_pua_on() {
                let ok = sys::set_hkcu_dword(EDGE_PUA_KEY, "", u32::from(!on));
                note(if ok { applied } else { blocked_text() });
            }
        }
        _ => {}
    }
}

pub(crate) fn toggle_defender(hwnd: HWND, kind: &str) {
    let Some(def) = def_snapshot().filter(|d| d.available) else {
        return open_uri(hwnd, "windowsdefender://threatsettings/");
    };
    if def.tamper {
        note(t!("Защита от подделки включена: откройте Безопасность Windows", "Tamper Protection is on: change it in Windows Security", ja: "改ざん防止がオンです: Windows セキュリティで変更してください", pt: "Proteção contra violação ativa: altere no Segurança do Windows", zh: "篡改防护已开启：请在 Windows 安全中心中更改", es: "Protección contra alteraciones activada: cámbialo en Seguridad de Windows", de: "Manipulationsschutz ist aktiv: in Windows-Sicherheit ändern", fr: "Protection contre les falsifications active : modifiez-la dans Sécurité Windows", tr: "Kurcalama koruması açık: Windows Güvenliği'nde değiştir", tw: "竄改防護已開啟：請在 Windows 安全性中變更", ko: "변조 방지가 켜져 있음: Windows 보안에서 변경하세요", uk: "Захист від підробки увімкнено: відкрийте Безпеку Windows", id: "Perlindungan Perusakan aktif: ubah di Keamanan Windows").into());
        return open_uri(hwnd, "windowsdefender://threatsettings/");
    }
    let applied = t!("Применено", "Applied", ja: "適用しました", pt: "Aplicado", zh: "已应用", es: "Aplicado", de: "Übernommen", fr: "Appliqué", tr: "Uygulandı", tw: "已套用", ko: "적용됨", uk: "Застосовано", id: "Diterapkan").to_string();
    let op = match kind {
        "realtime" => def.realtime.map(|on| SecOp::MpBool { prop: "DisableRealtimeMonitoring", value: on }),
        "behavior" => def.behavior.map(|on| SecOp::MpBool { prop: "DisableBehaviorMonitoring", value: on }),
        "ioav" => def.ioav.map(|on| SecOp::MpBool { prop: "DisableIOAVProtection", value: on }),
        "script" => def.script.map(|on| SecOp::MpBool { prop: "DisableScriptScanning", value: on }),
        "maps" => def.maps.map(|v| SecOp::MpU8 { prop: "MAPSReporting", value: match v { 0 => 2, _ => 0 } }),
        "samples" => def.samples.map(|v| SecOp::MpU8 { prop: "SubmitSamplesConsent", value: match v { 1 | 3 => 2, _ => 1 } }),
        _ => None,
    };
    if let Some(op) = op {
        dispatch_op(op, applied, blocked_text());
    } else {
        open_uri(hwnd, "windowsdefender://threatsettings/");
    }
}

/// Puts a quarantined file back. Defender allows that to an administrator only, so this asks through UAC.
pub(crate) fn restore(path: String) {
    std::thread::spawn(move || {
        use windows_sys::Win32::{
            Foundation::CloseHandle,
            System::Threading::{INFINITE, WaitForSingleObject},
            UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
        };
        let exe = std::path::PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_default()).join(r"Windows Defender\MpCmdRun.exe");
        let (verb, exe, args) = (wide("runas"), wide(&exe.to_string_lossy()), wide(&format!("-Restore -FilePath {}", quote_win_arg(&path))));
        let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        (info.lpVerb, info.lpFile, info.lpParameters) = (verb.as_ptr(), exe.as_ptr(), args.as_ptr());
        unsafe {
            if ShellExecuteExW(&mut info) != 0 && !info.hProcess.is_null() {
                WaitForSingleObject(info.hProcess, INFINITE);
                CloseHandle(info.hProcess);
            }
        }
        forget();
        note(if std::path::Path::new(&path).is_file() { t!("Файл восстановлен", "File restored", ja: "ファイルを復元しました", pt: "Arquivo restaurado", zh: "文件已还原", es: "Archivo restaurado", de: "Datei wiederhergestellt", fr: "Fichier restauré", tr: "Dosya geri yüklendi", tw: "檔案已還原", ko: "파일을 복원했습니다", uk: "Файл відновлено", id: "Berkas dipulihkan") } else { t!("Не восстановлено: отменено или файла уже нет в карантине", "Not restored: cancelled, or the file is no longer in quarantine", ja: "復元できませんでした: キャンセルされたか、検疫にありません", pt: "Não restaurado: cancelado ou o arquivo não está mais na quarentena", zh: "未还原：已取消，或文件已不在隔离区", es: "No restaurado: cancelado o el archivo ya no está en cuarentena", de: "Nicht wiederhergestellt: abgebrochen oder nicht mehr in Quarantäne", fr: "Non restauré : annulé ou fichier absent de la quarantaine", tr: "Geri yüklenmedi: iptal edildi veya dosya artık karantinada değil", tw: "未還原：已取消，或檔案已不在隔離區", ko: "복원하지 못했습니다: 취소했거나 격리 저장소에 없습니다", uk: "Не відновлено: скасовано або файлу вже немає в карантині", id: "Tidak dipulihkan: dibatalkan, atau berkasnya sudah tidak di karantina") }.into());
    });
}

/// Runs MpCmdRun in the background, one at a time, and says in the bottom bar how it ended.
pub(crate) fn defender(args: Vec<String>) {
    if BUSY.swap(true, SeqCst) {
        return;
    }
    if args[0] == "-Scan" {
        *history::LAST.lock().unwrap() = None;
    }
    std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        let exe = std::path::PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_default()).join(r"Windows Defender\MpCmdRun.exe");
        let scan = args[0] == "-Scan";
        let mark = if scan { history::mark() } else { None };
        let ok = std::process::Command::new(exe).args(&args).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
        let text = if scan {
            let text = history::said(ok, history::after(mark));
            *history::LAST.lock().unwrap() = Some(text.clone());
            text
        } else if ok {
            t!("Вирусные базы обновлены", "Virus definitions updated", ja: "ウイルス定義を更新しました", pt: "Definições de vírus atualizadas", zh: "病毒定义已更新", es: "Definiciones de virus actualizadas", de: "Virendefinitionen aktualisiert", fr: "Définitions de virus à jour", tr: "Virüs tanımları güncellendi", tw: "病毒定義已更新", ko: "바이러스 정의를 업데이트했습니다", uk: "Вірусні бази оновлено", id: "Definisi virus diperbarui").into()
        } else {
            history::failed().into()
        };
        BUSY.store(false, SeqCst);
        forget();
        note(text);
    });
    ping();
}
