//! What an organization prescribes for Winy on its PCs, in the place where Group Policy and MDM write (docs/company.md). Only
//! administrators can write there, so what stands there beats every switch of the person at the PC.
use crate::t;

pub const POLICY_KEY: &str = r"HKLM\SOFTWARE\Policies\Winy";

/// `ForceUpdates` = 1: updates install by themselves. They cannot be switched off and do not ask first.
pub fn updates_required() -> bool {
    crate::reg::get_dword(POLICY_KEY, "ForceUpdates") == Some(1)
}

/// Shown at the locked switches, and the answer when somebody tries anyway.
pub fn updates_required_text() -> &'static str {
    t!(
        "Обновления включила ваша организация: отключить их нельзя",
        "Your organization requires updates: they cannot be turned off",
        ja: "組織の設定により更新は必須です。オフにできません",
        pt: "Sua organização exige as atualizações: não é possível desativá-las",
        zh: "您的组织要求自动更新，无法关闭",
        es: "Su organización exige las actualizaciones: no se pueden desactivar",
        de: "Ihre Organisation schreibt Updates vor: sie lassen sich nicht abschalten",
        fr: "Votre organisation impose les mises à jour : impossible de les désactiver",
        tr: "Kuruluşunuz güncellemeleri zorunlu tutuyor: kapatılamaz",
        tw: "您的組織要求自動更新，無法關閉",
        ko: "조직에서 업데이트를 필수로 설정했습니다. 끌 수 없습니다",
        uk: "Оновлення ввімкнула ваша організація: вимкнути їх не можна", id: "Organisasi Anda mewajibkan pembaruan: tidak bisa dimatikan"
    )
}
