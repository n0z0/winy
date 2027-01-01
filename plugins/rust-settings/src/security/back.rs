//! "Tell me if this comes back", for what started by itself and is not there any more. The bar says what that is and tells it
//! (`common::autoruns::gone`); here only the wish is written down.
use super::{autoruns::tail, *};
use std::sync::atomic::Ordering::SeqCst;
use winy_common::{autoruns::{self, Entry, State, gone}, notices::{Kind, Notice}};

static OPEN: AtomicBool = AtomicBool::new(false);
const MOST: usize = 200;

/// Nobody would tell it otherwise.
fn useful() -> bool {
    autoruns::warn_on() && crate::rows::topbar_installed()
}

/// Instead of "Switch off" when there is nothing to switch off any more. Empty: it is there, or it is watched anyway.
pub(super) fn rows_of(n: &Notice) -> Vec<Row> {
    let Some(id) = Some(n).filter(|n| matches!(n.kind, Kind::Autorun | Kind::Mismatch) && useful()).and_then(gone::of_notice) else { return vec![] };
    let state = if gone::is_task(&id) { task_off::state(&n.name) } else { State::Gone };
    let watched = || task_off::taken_off(&n.name) && (state == State::Off || autoruns::watched().iter().any(|p| p.eq_ignore_ascii_case(&n.name)));
    if state == State::On || gone::is_task(&id) && watched() || id.starts_with("Service|") && autoruns::service_starts(&n.name) {
        return vec![];
    }
    let about = if state == State::Off { task_off::is_off() } else { t!("Winy не увидела этого, когда смотрела в последний раз", "Winy did not see it the last time it looked", ja: "前回の確認時には見つかりませんでした", pt: "O Winy não o viu na última vez que olhou", zh: "Winy 上次查看时没有看到它", es: "Winy no lo vio la última vez que miró", de: "Winy hat es beim letzten Mal nicht gesehen", fr: "Winy ne l’a pas vu la dernière fois", tr: "Winy son baktığında bunu görmedi", tw: "Winy 上次查看時沒有看到它", ko: "Winy가 마지막으로 확인했을 때는 없었습니다", uk: "Winy не побачила цього, коли дивилася востаннє", id: "Winy tidak melihatnya saat terakhir memeriksa") };
    let wanted = gone::wanted(&id);
    vec![Row::Info(about.into(), String::new()), Row::Item(tell().into(), on_label(wanted), Cmd::AutorunBack(id))]
}

/// For a notice about something that came back: no good news.
pub(super) fn is_back(n: &Notice) -> Option<Row> {
    n.how.ends_with(gone::BACK).then(|| Row::State(gone::back_text().into(), String::new(), Tone::Todo))
}

fn tell() -> &'static str {
    t!("Сообщить, если вернётся", "Tell me if this comes back", ja: "戻ってきたら知らせる", pt: "Avisar se voltar", zh: "如果它回来就告诉我", es: "Avisarme si vuelve", de: "Melden, wenn es wiederkommt", fr: "Me prévenir si ça revient", tr: "Geri gelirse haber ver", tw: "如果它回來就告訴我", ko: "다시 나타나면 알려주기", uk: "Повідомити, якщо повернеться", id: "Beri tahu kalau ini muncul lagi")
}

/// The last group of "What starts by itself", folded. What was there before Winy came has no notice, but it has a line here.
/// `now`: what the page shows above, and so is not gone.
pub(super) fn rows<'a>(now: impl Iterator<Item = &'a Entry>) -> Vec<Row> {
    let list = if useful() { gone::list(now) } else { vec![] };
    if list.is_empty() {
        return vec![];
    }
    let open = OPEN.load(SeqCst);
    let head = t!("Больше не видно", "Not seen any more", ja: "もう見つからないもの", pt: "Não visto mais", zh: "不再看到", es: "Ya no se ve", de: "Nicht mehr gesehen", fr: "N’est plus visible", tr: "Artık görülmüyor", tw: "不再看到", ko: "더 이상 보이지 않음", uk: "Більше не видно", id: "Tidak terlihat lagi");
    let mut out = vec![Row::Header(head.into()), Row::Item(format!("{head} ({})", list.len()), super::autoruns::fold_label(open).into(), Cmd::AutorunGone)];
    if open {
        out.push(Row::Info(t!("Раньше запускалось само. Обновления часто убирают своё и возвращают, поэтому Winy скажет только о том, что вы включите здесь, по одному разу", "These started by themselves before. Updates often take theirs out and put them back, so Winy tells only about the ones you switch on here, once each", ja: "以前は自動で起動していました。更新はよく項目を外して戻すため、ここでオンにしたものだけを 1 回ずつ知らせます", pt: "Antes iniciavam sozinhos. Atualizações costumam tirar os seus e pôr de volta, por isso o Winy avisa só dos que você ativar aqui, uma vez cada", zh: "它们以前会自行启动。更新经常移除再放回自己的项目，所以 Winy 只提醒您在这里开启的，每个一次", es: "Antes se iniciaban solos. Las actualizaciones suelen quitar los suyos y volver a ponerlos, así que Winy avisa solo de los que actives aquí, una vez cada uno", de: "Sie starteten früher von selbst. Updates nehmen ihre oft heraus und setzen sie wieder ein, darum meldet Winy nur die, die Sie hier einschalten, je einmal", fr: "Ils démarraient seuls auparavant. Les mises à jour retirent souvent les leurs puis les remettent : Winy ne signale que ceux que vous activez ici, une fois chacun", tr: "Bunlar eskiden kendiliğinden başlıyordu. Güncellemeler kendilerininkini sık sık çıkarıp geri koyar; Winy yalnızca burada açtıklarınızı, birer kez bildirir", tw: "它們以前會自行啟動。更新經常移除再放回自己的項目，所以 Winy 只提醒您在這裡開啟的，每個一次", ko: "전에는 스스로 시작했습니다. 업데이트는 자기 항목을 자주 뺐다가 다시 넣으므로, 여기서 켠 것만 한 번씩 알립니다", uk: "Раніше запускалося само. Оновлення часто прибирають своє й повертають, тож Winy скаже лише про те, що ви ввімкнете тут, по одному разу", id: "Dulu semua ini menyala sendiri. Pembaruan sering mencabut miliknya lalu memasangnya lagi, jadi Winy hanya memberi tahu yang Anda nyalakan di sini, masing-masing sekali").into(), String::new()));
        out.extend(list.iter().take(MOST).map(|(id, wanted)| Row::Item(tail(gone::name(id), 48), on_label(*wanted), Cmd::AutorunBack(id.clone()))));
        if list.len() > MOST {
            out.push(Row::Info(format!("+ {}", list.len() - MOST), String::new()));
        }
    }
    out
}

pub(crate) fn autorun_gone() {
    OPEN.fetch_xor(true, SeqCst);
}

pub(crate) fn autorun_back(id: String) {
    if !gone::want(&id, !gone::wanted(&id)) {
        note(super::defender::blocked_text());
    }
}
