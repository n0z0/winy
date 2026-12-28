//! "Known leaks": switches that close ways in and out which attacks really use, but which Windows leaves open. Each one keeps
//! what was there before under `HKLM\SOFTWARE\Winy\shield` and puts exactly that back when it is turned off.
use super::{defender::{blocked_text, def_snapshot}, ops::dispatch_op, *};
use winy_common::{reg, svc};

/// The switches, by the word `--sec shield <word> 0|1` takes.
pub(super) const IDS: [&str; 4] = ["smb", "names", "recall", "attack"];
const SAVED: &str = r"HKLM\SOFTWARE\Winy\shield";
const RULE: &str = "Winy: no Windows sign-in to the internet";
/// Every public address; home networks, VPNs (100.64.0.0/10) and this PC stay reachable.
const PUBLIC: &str = "1.0.0.0-9.255.255.255,11.0.0.0-100.63.255.255,100.128.0.0-126.255.255.255,128.0.0.0-169.253.255.255,169.255.0.0-172.15.255.255,172.32.0.0-192.167.255.255,192.169.0.0-223.255.255.255,2000::-3fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff";
const WEB_CLIENT: &str = "WebClient"; // the same sign-in over HTTP (WebDAV)

/// key, name, the value that protects.
const NAMES: [(&str, &str, u32); 2] = [
    (r"HKLM\SOFTWARE\Policies\Microsoft\Windows NT\DNSClient", "EnableMulticast", 0), // LLMNR: any device may answer
    (r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Internet Settings\WinHttp", "DisableWpad", 1), // a proxy offered by the network
];
const AI: &str = r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsAI";
const RECALL: [(&str, &str, u32); 3] = [(AI, "AllowRecallEnablement", 0), (AI, "DisableAIDataAnalysis", 1), (AI, "DisableClickToDo", 1)];

const ASR: &str = r"HKLM\SOFTWARE\Policies\Microsoft\Windows Defender\Windows Defender Exploit Guard\ASR";
/// Attack surface reduction: the rules that hardly ever stop an honest program.
const ASR_RULES: [&str; 7] = [
    "56a863a9-875e-4185-98a7-b882c64b5ce5", // signed drivers with known holes
    "9e6c4e1f-7d60-472f-ba1a-a39ef669e4b2", // reading passwords out of lsass
    "e6db77e5-3df2-4cf1-b95a-636979351e5b", // staying through a WMI subscription
    "d3e037e1-3eb8-44c8-a917-57927947596d", // JavaScript and VBScript starting a download
    "be9ba2d9-53ea-4cdc-84e5-9b1eeee46550", // programs out of an e-mail
    "3b576869-a4ec-4529-8536-b80a7769e899", // Office writing programs
    "7674ba52-37eb-4a4f-a9a1-f0f9a1619a2c", // Adobe Reader starting programs
];

fn text(v: Option<String>) -> String { v.map_or_else(|| "absent".into(), |v| format!("={v}")) }

/// Keeps the value of the first time only: a second "on" must not take our own value for the old one.
fn keep(name: &str, now: Option<String>) -> bool {
    reg::exists(SAVED, Some(name)) || reg::set_text(SAVED, name, &text(now))
}

/// What to write back: None when nothing was kept, Some(None) when there was no value.
fn kept(name: &str) -> Option<Option<String>> {
    reg::get_text(SAVED, name).map(|v| v.strip_prefix('=').map(String::from))
}

fn forget_kept(name: &str) -> bool { reg::delete_value(SAVED, name) }

fn dwords_on(list: &[(&str, &str, u32)]) -> bool { list.iter().all(|&(k, n, v)| reg::get_dword(k, n) == Some(v)) }

fn set_dwords(list: &[(&str, &str, u32)], on: bool) -> bool {
    // every one is tried, whatever the others did
    list.iter().map(|&(k, n, v)| {
        if on {
            return keep(n, reg::get_dword(k, n).map(|d| d.to_string())) && reg::set_dword(k, n, v);
        }
        match kept(n) {
            Some(Some(old)) => old.parse().is_ok_and(|d| reg::set_dword(k, n, d)) && forget_kept(n),
            Some(None) => reg::delete_value(k, n) && forget_kept(n),
            None => reg::get_dword(k, n) != Some(v) || reg::delete_value(k, n),
        }
    }).fold(true, |all, ok| all && ok)
}

fn asr_on() -> bool {
    let rules = format!(r"{ASR}\Rules");
    reg::get_dword(ASR, "ExploitGuard_ASR_Rules") == Some(1) && ASR_RULES.iter().all(|r| reg::get_text(&rules, r).as_deref() == Some("1"))
}

fn set_asr(on: bool) -> bool {
    let rules = format!(r"{ASR}\Rules");
    let each = ASR_RULES.iter().map(|r| {
        if on {
            return keep(r, reg::get_text(&rules, r)) && reg::set_text(&rules, r, "1");
        }
        match kept(r) {
            Some(Some(old)) => reg::set_text(&rules, r, &old) && forget_kept(r),
            _ => reg::delete_value(&rules, r) && forget_kept(r),
        }
    }).fold(true, |all, ok| all && ok);
    let main = set_dwords(&[(ASR, "ExploitGuard_ASR_Rules", 1)], on);
    if !on {
        reg::delete_empty_key(&rules);
        reg::delete_empty_key(ASR);
    }
    each && main
}

mod firewall {
    use super::{PUBLIC, RULE};
    use windows::Win32::{
        Foundation::VARIANT_TRUE,
        NetworkManagement::WindowsFirewall::{INetFwPolicy2, INetFwRule, INetFwRules, NET_FW_ACTION_BLOCK, NET_FW_PROFILE2_ALL, NET_FW_RULE_DIR_OUT, NetFwPolicy2, NetFwRule},
        System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
    };
    use windows::core::{BSTR, Result};

    fn rules() -> Result<INetFwRules> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED); // already initialized on this thread (either model) is fine
            CoCreateInstance::<_, INetFwPolicy2>(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)?.Rules()
        }
    }

    pub fn on() -> bool {
        rules().and_then(|r| unsafe { r.Item(&BSTR::from(RULE))?.Enabled() }).is_ok_and(|e| e.as_bool())
    }

    pub fn set(on: bool) -> bool {
        let go = || -> Result<()> {
            let list = rules()?;
            unsafe {
                list.Remove(&BSTR::from(RULE))?; // an unknown name is no error; never two of them
                if on {
                    let r: INetFwRule = CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER)?;
                    r.SetName(&BSTR::from(RULE))?;
                    r.SetProtocol(6)?; // TCP; before the ports, which it gives a meaning
                    r.SetRemotePorts(&BSTR::from("139,445"))?;
                    r.SetRemoteAddresses(&BSTR::from(PUBLIC))?;
                    r.SetDirection(NET_FW_RULE_DIR_OUT)?;
                    r.SetProfiles(NET_FW_PROFILE2_ALL.0)?;
                    r.SetAction(NET_FW_ACTION_BLOCK)?;
                    r.SetEnabled(VARIANT_TRUE)?;
                    list.Add(&r)?;
                }
            }
            Ok(())
        };
        go().is_ok()
    }
}

fn smb_on() -> bool { firewall::on() && svc::start_mode(WEB_CLIENT).is_none_or(|m| m == "disabled") }

fn set_smb(on: bool) -> bool {
    let wall = firewall::set(on);
    let Some(now) = svc::start_mode(WEB_CLIENT) else { return wall }; // not every Windows has it
    let web = if on {
        let ok = keep(WEB_CLIENT, Some(now.into())) && svc::set_start(WEB_CLIENT, "disabled");
        svc::stop(WEB_CLIENT); // false when it does not run: fine
        ok
    } else {
        match kept(WEB_CLIENT) {
            Some(Some(old)) => svc::set_start(WEB_CLIENT, &old) && forget_kept(WEB_CLIENT),
            _ => true,
        }
    };
    wall && web
}

/// As administrator. `id` is one of `IDS`, or "all".
pub(super) fn apply(id: &str, on: bool) -> bool {
    let ok = match id {
        "smb" => set_smb(on),
        "names" => set_dwords(&NAMES, on),
        "recall" => set_dwords(&RECALL, on),
        "attack" => set_asr(on),
        "all" => IDS.iter().map(|i| apply(i, on)).fold(true, |all, ok| all && ok),
        _ => false,
    };
    reg::delete_empty_key(SAVED);
    ok
}

/// Read on the first look and after a change: the firewall's list is too long for every frame.
static STATE: Mutex<Option<[bool; IDS.len()]>> = Mutex::new(None);

pub(super) fn forget_state() { *STATE.lock().unwrap() = None; }

fn state() -> [bool; IDS.len()] {
    *STATE.lock().unwrap().get_or_insert_with(|| [smb_on(), dwords_on(&NAMES), dwords_on(&RECALL), asr_on()])
}

pub(super) fn all_on() -> bool { state().iter().all(|&on| on) }

pub(super) fn summary() -> String {
    let n = state().iter().filter(|&&on| on).count();
    tf!("Включено: {} из {}.", "{} of {} are on.", ja: "{} / {} がオン。", pt: "{} de {} ativadas.", zh: "已开启 {} / {}。", es: "{} de {} activadas.", de: "{} von {} sind an.", fr: "{} sur {} activées.", tr: "Açık: {} / {}.", tw: "已開啟 {} / {}。", ko: "{} / {} 켜짐.", uk: "Увімкнено: {} з {}.", cs: "Zapnuto: {} z {}.", id: "{} dari {} aktif.", n, IDS.len())
}

pub(crate) fn shield(i: usize) {
    if let Some(on) = state().get(i) {
        send(IDS[i], !on);
    }
}

pub(crate) fn shield_all() { send("all", true); }

fn send(id: &'static str, on: bool) {
    let done = t!("Применено. Полностью — после перезагрузки", "Applied. Fully in force after a restart", ja: "適用しました。再起動後に完全に有効になります", pt: "Aplicado. Vale por completo após reiniciar", zh: "已应用，重启后完全生效", es: "Aplicado. Rige por completo tras reiniciar", de: "Übernommen. Voll wirksam nach einem Neustart", fr: "Appliqué. Pleinement actif après un redémarrage", tr: "Uygulandı. Yeniden başlatınca tamamen geçerli", tw: "已套用，重新啟動後完全生效", ko: "적용됨. 다시 시작하면 완전히 적용됩니다", uk: "Застосовано. Повністю — після перезавантаження", cs: "Použito. Plně platí po restartu", id: "Diterapkan. Berlaku penuh setelah mulai ulang");
    dispatch_op(SecOp::Shield(id, on), done.into(), blocked_text());
}

pub(super) fn rows() -> Vec<Row> {
    let mut out = vec![Row::Header(title_of(SecView::Shield))];
    if !all_on() {
        out.push(Row::Cycle(t!("Включить всё сразу", "Turn everything on", ja: "すべてオンにする", pt: "Ativar tudo", zh: "全部开启", es: "Activar todo", de: "Alles einschalten", fr: "Tout activer", tr: "Hepsini aç", tw: "全部開啟", ko: "모두 켜기", uk: "Увімкнути все одразу", cs: "Zapnout vše", id: "Aktifkan semuanya").into(), String::new, Op::ShieldAll));
    }
    out.extend([
        Row::Switch(t!("Не отправлять пароль Windows в интернет", "Never send the Windows password to the internet", ja: "Windows のパスワードをインターネットに送信しない", pt: "Nunca enviar a senha do Windows à internet", zh: "绝不把 Windows 密码发送到互联网", es: "No enviar nunca la contraseña de Windows a internet", de: "Das Windows-Kennwort nie ins Internet senden", fr: "Ne jamais envoyer le mot de passe Windows sur Internet", tr: "Windows parolasını internete asla gönderme", tw: "絕不將 Windows 密碼傳送到網際網路", ko: "Windows 암호를 인터넷으로 보내지 않기", uk: "Не надсилати пароль Windows в інтернет", cs: "Nikdy neposílat heslo Windows do internetu", id: "Jangan pernah mengirim kata sandi Windows ke internet").into(), || Some(state()[0]), Op::Shield(0)),
        Row::Info(t!("Папка с ярлыком-ловушкой может его выдать (CVE-2026-32202)", "Just opening a folder with a trap shortcut can leak it (CVE-2026-32202)", ja: "罠のショートカットがあるフォルダーを開くだけで漏れることがあります (CVE-2026-32202)", pt: "Abrir uma pasta com um atalho-armadilha já pode vazá-la (CVE-2026-32202)", zh: "只要打开含陷阱快捷方式的文件夹就可能泄露 (CVE-2026-32202)", es: "Abrir una carpeta con un acceso directo trampa ya puede filtrarla (CVE-2026-32202)", de: "Schon ein Ordner mit einer Fallen-Verknüpfung kann es verraten (CVE-2026-32202)", fr: "Ouvrir un dossier contenant un raccourci piégé suffit à le divulguer (CVE-2026-32202)", tr: "Tuzak kısayol içeren bir klasörü açmak bile sızdırabilir (CVE-2026-32202)", tw: "只要開啟含陷阱捷徑的資料夾就可能外洩 (CVE-2026-32202)", ko: "함정 바로 가기가 있는 폴더를 여는 것만으로 유출될 수 있습니다 (CVE-2026-32202)", uk: "Тека з ярликом-пасткою може його видати (CVE-2026-32202)", cs: "Stačí otevřít složku s nastraženým zástupcem (CVE-2026-32202)", id: "Membuka folder berisi pintasan jebakan saja sudah bisa membocorkannya (CVE-2026-32202)").into(), String::new()),
        Row::Info(t!("Домашняя сеть работает как раньше", "Your home network works as before", ja: "家庭内ネットワークはそのまま使えます", pt: "A rede de casa segue igual", zh: "家庭网络不受影响", es: "La red de casa sigue igual", de: "Das Heimnetz läuft wie bisher", fr: "Le réseau local fonctionne comme avant", tr: "Ev ağı aynen çalışır", tw: "家用網路不受影響", ko: "홈 네트워크는 그대로입니다", uk: "Домашня мережа працює як раніше", cs: "Domácí síť funguje jako dřív", id: "Jaringan di rumah tetap seperti biasa").into(), String::new()),
        Row::Switch(t!("Не верить чужим устройствам в Wi‑Fi", "Do not trust strangers on the same Wi‑Fi", ja: "同じ Wi‑Fi の他人の端末を信用しない", pt: "Não confiar em estranhos no mesmo Wi‑Fi", zh: "不信任同一 Wi‑Fi 中的陌生设备", es: "No fiarse de extraños en la misma Wi‑Fi", de: "Fremden Geräten im selben WLAN nicht trauen", fr: "Ne pas se fier aux inconnus sur le même Wi‑Fi", tr: "Aynı Wi‑Fi'deki yabancılara güvenme", tw: "不信任同一 Wi‑Fi 中的陌生裝置", ko: "같은 Wi‑Fi의 낯선 기기를 믿지 않기", uk: "Не довіряти чужим пристроям у Wi‑Fi", cs: "Nevěřit cizím zařízením na stejné Wi‑Fi", id: "Jangan percaya orang asing di Wi‑Fi yang sama").into(), || Some(state()[1]), Op::Shield(1)),
        Row::Info(t!("Чужое устройство не сможет выдать себя за сервер или прокси (LLMNR, WPAD)", "A stranger's device can no longer pose as a server or proxy (LLMNR, WPAD)", ja: "他人の端末がサーバーやプロキシになりすませなくなります (LLMNR、WPAD)", pt: "Um aparelho estranho não pode mais se passar por servidor ou proxy (LLMNR, WPAD)", zh: "陌生设备无法再冒充服务器或代理 (LLMNR、WPAD)", es: "Un equipo ajeno ya no puede hacerse pasar por servidor o proxy (LLMNR, WPAD)", de: "Ein fremdes Gerät kann sich nicht mehr als Server oder Proxy ausgeben (LLMNR, WPAD)", fr: "Un appareil inconnu ne peut plus se faire passer pour un serveur ou un proxy (LLMNR, WPAD)", tr: "Yabancı bir cihaz artık sunucu veya proxy gibi davranamaz (LLMNR, WPAD)", tw: "陌生裝置無法再冒充伺服器或 Proxy (LLMNR、WPAD)", ko: "낯선 기기가 서버나 프록시인 척할 수 없습니다 (LLMNR, WPAD)", uk: "Чужий пристрій не зможе видати себе за сервер або проксі (LLMNR, WPAD)", cs: "Cizí zařízení se už nemůže vydávat za server ani proxy (LLMNR, WPAD)", id: "Perangkat orang asing tidak bisa lagi menyamar sebagai server atau proksi (LLMNR, WPAD)").into(), String::new()),
        Row::Switch(t!("Убрать Recall и Click to Do", "Remove Recall and Click to Do", ja: "Recall と Click to Do を取り除く", pt: "Remover o Recall e o Click to Do", zh: "移除 Recall 和 Click to Do", es: "Quitar Recall y Click to Do", de: "Recall und Click to Do entfernen", fr: "Retirer Recall et Click to Do", tr: "Recall ve Click to Do'yu kaldır", tw: "移除 Recall 和 Click to Do", ko: "Recall과 Click to Do 제거", uk: "Прибрати Recall і Click to Do", cs: "Odebrat Recall a Click to Do", id: "Hapus Recall dan Click to Do").into(), || Some(state()[2]), Op::Shield(2)),
        Row::Info(t!("Windows не фотографирует экран. Уже сохранённые снимки будут удалены", "Windows takes no pictures of your screen. Those already saved are deleted", ja: "Windows は画面を撮影しません。保存済みの画像は削除されます", pt: "O Windows não fotografa sua tela. As capturas já salvas são apagadas", zh: "Windows 不再截取你的屏幕，已保存的快照会被删除", es: "Windows no captura su pantalla. Las capturas ya guardadas se borran", de: "Windows macht keine Bilder vom Bildschirm. Schon gespeicherte werden gelöscht", fr: "Windows ne photographie plus l’écran. Les captures déjà enregistrées sont supprimées", tr: "Windows ekranınızın görüntüsünü almaz. Kaydedilmiş olanlar silinir", tw: "Windows 不再擷取您的螢幕，已儲存的快照會被刪除", ko: "Windows가 화면을 찍지 않습니다. 이미 저장된 스냅샷은 삭제됩니다", uk: "Windows не фотографує екран. Уже збережені знімки буде видалено", cs: "Windows nefotí obrazovku. Už uložené snímky se smažou", id: "Windows tidak memotret layar Anda. Yang sudah tersimpan dihapus").into(), String::new()),
        Row::Switch(t!("Блокировать приёмы вирусов", "Block the tricks of malware", ja: "マルウェアの手口をブロック", pt: "Bloquear os truques de malware", zh: "阻止恶意软件的常用手法", es: "Bloquear los trucos del malware", de: "Die Tricks von Schadsoftware blockieren", fr: "Bloquer les ruses des logiciels malveillants", tr: "Kötü amaçlı yazılım hilelerini engelle", tw: "封鎖惡意軟體的常用手法", ko: "악성 코드의 수법 차단", uk: "Блокувати прийоми вірусів", cs: "Blokovat triky malwaru", id: "Blokir akal-akalan malware").into(), || Some(state()[3]), Op::Shield(3)),
        Row::Info(t!("Кража паролей из памяти, дырявые драйверы, программы из почты и документов", "Stealing passwords from memory, drivers with holes, programs hidden in mail and documents", ja: "メモリからのパスワード窃取、脆弱なドライバー、メールや文書に潜むプログラム", pt: "Roubo de senhas da memória, drivers vulneráveis, programas em e-mails e documentos", zh: "从内存窃取密码、有漏洞的驱动程序、邮件和文档中的程序", es: "Robo de contraseñas de la memoria, controladores vulnerables, programas en correos y documentos", de: "Kennwortdiebstahl aus dem Speicher, löchrige Treiber, Programme in Mails und Dokumenten", fr: "Vol de mots de passe en mémoire, pilotes vulnérables, programmes cachés dans les mails et documents", tr: "Bellekten parola çalma, açığı olan sürücüler, posta ve belgelerdeki programlar", tw: "從記憶體竊取密碼、有漏洞的驅動程式、郵件和文件中的程式", ko: "메모리에서 암호 훔치기, 취약한 드라이버, 메일과 문서 속 프로그램", uk: "Крадіжка паролів з пам’яті, діряві драйвери, програми з пошти й документів", cs: "Krádež hesel z paměti, děravé ovladače, programy v poště a dokumentech", id: "Mencuri kata sandi dari memori, driver yang berlubang, program tersembunyi di email dan dokumen").into(), String::new()),
    ]);
    if def_snapshot().is_some_and(|d| !d.available) {
        out.push(Row::Info(t!("Последний работает только с Microsoft Defender: он сейчас выключен", "The last one needs Microsoft Defender, which is off now", ja: "最後の項目には Microsoft Defender が必要ですが、現在オフです", pt: "O último precisa do Microsoft Defender, que está desativado", zh: "最后一项需要 Microsoft Defender，目前已关闭", es: "El último necesita Microsoft Defender, que está desactivado", de: "Der letzte braucht Microsoft Defender, der gerade aus ist", fr: "Le dernier a besoin de Microsoft Defender, actuellement désactivé", tr: "Sonuncusu, şu an kapalı olan Microsoft Defender'ı gerektirir", tw: "最後一項需要 Microsoft Defender，目前已關閉", ko: "마지막 항목에는 지금 꺼져 있는 Microsoft Defender가 필요합니다", uk: "Останній працює лише з Microsoft Defender: зараз він вимкнений", cs: "Poslední potřebuje Microsoft Defender, který je teď vypnutý", id: "Yang terakhir perlu Microsoft Defender, yang sekarang nonaktif").into(), String::new()));
    }
    out.extend([
        Row::Header(t!("Всегда включено в Winy", "Always on in Winy", ja: "Winy で常に有効", pt: "Sempre ativo no Winy", zh: "Winy 中始终开启", es: "Siempre activo en Winy", de: "In Winy immer an", fr: "Toujours actif dans Winy", tr: "Winy'de her zaman açık", tw: "Winy 中一律開啟", ko: "Winy에서 항상 켜짐", uk: "Завжди ввімкнено у Winy", cs: "Ve Winy vždy zapnuto", id: "Selalu aktif di Winy").into()),
        Row::Info(t!("Win+R предупреждает, если вставлена команда-ловушка с поддельной «проверки»", "Win+R warns when a trap command from a fake \"I am not a robot\" check is pasted", ja: "偽の「ロボットではありません」確認の罠コマンドを貼り付けると Win+R が警告します", pt: "O Win+R avisa quando se cola um comando-armadilha de uma verificação falsa", zh: "粘贴假“我不是机器人”验证的陷阱命令时，Win+R 会发出警告", es: "Win+R avisa si se pega un comando trampa de una comprobación falsa", de: "Win+R warnt, wenn ein Fallen-Befehl aus einer falschen „Kein Roboter“-Prüfung eingefügt wird", fr: "Win+R avertit si l’on colle une commande piégée d’un faux contrôle « pas un robot »", tr: "Sahte \"robot değilim\" kontrolünden tuzak komut yapıştırılınca Win+R uyarır", tw: "貼上假「我不是機器人」驗證的陷阱命令時，Win+R 會發出警告", ko: "가짜 \"로봇이 아닙니다\" 확인의 함정 명령을 붙여넣으면 Win+R이 경고합니다", uk: "Win+R попереджає, якщо вставлено команду-пастку з підробленої «перевірки»", cs: "Win+R varuje, když se vloží nastražený příkaz z falešné kontroly", id: "Win+R memperingatkan saat perintah jebakan dari pemeriksaan \"Saya bukan robot\" palsu ditempelkan").into(), String::new()),
        Row::Info(t!("Winy Explorer не берёт значки с чужих серверов и показывает, что скрывает ярлык", "Winy Explorer takes no icons from strangers' servers and shows what a shortcut hides", ja: "Winy Explorer は他人のサーバーからアイコンを取得せず、ショートカットが隠す内容を表示します", pt: "O Winy Explorer não busca ícones em servidores estranhos e mostra o que um atalho esconde", zh: "Winy Explorer 不从陌生服务器加载图标，并显示快捷方式隐藏的内容", es: "Winy Explorer no carga iconos de servidores ajenos y muestra lo que oculta un acceso directo", de: "Winy Explorer lädt keine Symbole von fremden Servern und zeigt, was eine Verknüpfung verbirgt", fr: "Winy Explorer ne charge pas d’icônes de serveurs inconnus et montre ce qu’un raccourci cache", tr: "Winy Explorer yabancı sunuculardan simge almaz ve kısayolun gizlediğini gösterir", tw: "Winy Explorer 不從陌生伺服器載入圖示，並顯示捷徑隱藏的內容", ko: "Winy Explorer는 낯선 서버에서 아이콘을 가져오지 않고 바로 가기가 숨긴 내용을 보여 줍니다", uk: "Winy Explorer не бере значки з чужих серверів і показує, що приховує ярлик", cs: "Winy Explorer nebere ikony z cizích serverů a ukáže, co zástupce skrývá", id: "Winy Explorer tidak mengambil ikon dari server asing dan menunjukkan apa yang disembunyikan pintasan").into(), String::new()),
    ]);
    out
}

/// The card's picture: a padlock.
pub(super) unsafe fn padlock(g: *mut windows_sys::Win32::Graphics::GdiPlus::GpGraphics, pen: *mut windows_sys::Win32::Graphics::GdiPlus::GpPen, ax: &dyn Fn(f32) -> f32, ay: &dyn Fn(f32) -> f32, k: f32) {
    unsafe {
        super::icons::stroke_round_box(g, pen, ax(5.0), ay(10.6), 14.0 * k, 9.6 * k, 3.6 * k);
        super::icons::stroke_arc(g, pen, ax(12.0), ay(8.4), 4.2 * k, 180.0, 180.0, false);
        super::icons::stroke_poly(g, pen, &[(ax(12.0), ay(14.2)), (ax(12.0), ay(16.6))], false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_gives_back_what_was_there() {
        let root = format!(r"HKCU\Software\Winy\test-shield-{}", std::process::id());
        // the same steps on a key of the test's own; `keep` writes to HKLM, which needs an administrator
        if !super::super::ops::is_admin() {
            return;
        }
        let list = [(root.as_str(), "winy-test-had", 0u32), (root.as_str(), "winy-test-none", 1)];
        assert!(reg::set_dword(&root, "winy-test-had", 7));
        assert!(set_dwords(&list, true) && set_dwords(&list, true)); // twice: the old value is still the person's
        assert!(dwords_on(&list));
        assert!(set_dwords(&list, false));
        assert_eq!((reg::get_dword(&root, "winy-test-had"), reg::get_dword(&root, "winy-test-none")), (Some(7), None));
        assert!(kept("winy-test-had").is_none() && kept("winy-test-none").is_none());
        reg::delete_value(&root, "winy-test-had");
        reg::delete_empty_key(&root);
    }

    #[test]
    fn home_networks_stay_reachable() {
        let blocked = |ip: &str| {
            let ip: std::net::Ipv4Addr = ip.parse().unwrap();
            PUBLIC.split(',').filter_map(|r| r.split_once('-')).filter_map(|(a, b)| Some((a.parse::<std::net::Ipv4Addr>().ok()?, b.parse::<std::net::Ipv4Addr>().ok()?))).any(|(a, b)| (a..=b).contains(&ip))
        };
        for home in ["10.0.0.1", "10.255.255.255", "172.16.0.1", "172.31.255.255", "192.168.0.1", "192.168.255.255", "169.254.1.1", "127.0.0.1", "100.64.0.1", "100.127.255.255"] {
            assert!(!blocked(home), "{home}");
        }
        for out in ["1.1.1.1", "8.8.8.8", "9.255.255.255", "11.0.0.1", "100.63.0.1", "100.128.0.1", "172.15.0.1", "172.32.0.1", "192.167.0.1", "192.169.0.1", "223.255.255.255"] {
            assert!(blocked(out), "{out}");
        }
    }
}
