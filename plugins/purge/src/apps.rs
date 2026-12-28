//! The apps to remove as Windows lists them, and the removal of one.
use super::*;

pub(crate) enum Item {
    Appx { full: String, name: String },
    Prov { pkg: String, name: String },
}

fn ps(script: &str, limit: Duration) -> End {
    limited::run("powershell", &["-NoProfile", "-NonInteractive", "-Command", script], limit)
}

impl Item {
    /// What left.rs calls it.
    pub(crate) fn key(&self) -> String {
        match self {
            Item::Appx { name, .. } => format!("appx|{name}"),
            Item::Prov { name, .. } => format!("prov|{name}"),
        }
    }
}

/// Removes one app; the reason of a failure is its output.
pub(crate) fn remove(i: &Item) -> End {
    let command = match i {
        Item::Appx { full, .. } => format!("Remove-AppxPackage -Package '{full}' -AllUsers -ErrorAction Stop"),
        Item::Prov { pkg, .. } => format!("Remove-AppxProvisionedPackage -Online -PackageName '{pkg}' -ErrorAction Stop | Out-Null"),
    };
    ps(&format!("try {{ {command} }} catch {{ $_.Exception.Message; exit 1 }}"), APP_TIME)
}

/// `appx|FullName|Name|NonRemovable` and `prov|PackageName|DisplayName` lines of the listing script.
pub(crate) fn parse(out: &str) -> Vec<Item> {
    let mut v = vec![];
    for l in out.lines().map(str::trim) {
        let f: Vec<&str> = l.split('|').collect();
        // a name with a quote would break out of the removal command: such a package is left alone
        if f.iter().any(|x| x.contains('\'')) {
            continue;
        }
        match f.as_slice() {
            ["appx", full, name, nonremovable] if *nonremovable != "True" && is_junk(name) => v.push(Item::Appx { full: full.to_string(), name: name.to_string() }),
            ["prov", pkg, name] if is_junk(name) => v.push(Item::Prov { pkg: pkg.to_string(), name: name.to_string() }),
            _ => {}
        }
    }
    v
}

pub(crate) fn found() -> Result<Vec<Item>, String> {
    let listing = ps(r#"Get-AppxPackage -AllUsers | ForEach-Object { "appx|$($_.PackageFullName)|$($_.Name)|$($_.NonRemovable)" }; Get-AppxProvisionedPackage -Online | ForEach-Object { "prov|$($_.PackageName)|$($_.DisplayName)" }"#, APP_TIME);
    let (ok, out) = match listing {
        End::Done(ok, out) => (ok, out),
        End::Late | End::Skipped => (false, String::new()),
    };
    if !ok && out.trim().is_empty() {
        return Err(t!("не удалось получить список приложений (нужны права администратора)", "cannot list apps (run as administrator)", ja: "アプリの一覧を取得できません (管理者として実行してください)", pt: "não foi possível listar os aplicativos (execute como administrador)", zh: "无法列出应用（请以管理员身份运行）", es: "no se pueden listar las aplicaciones (ejecuta como administrador)", de: "Apps können nicht aufgelistet werden (als Administrator ausführen)", fr: "impossible de lister les applications (exécutez en tant qu’administrateur)", tr: "uygulamalar listelenemedi (yönetici olarak aç)", tw: "無法列出應用程式（請以系統管理員身分執行）", uk: "не вдалося отримати список програм (потрібні права адміністратора)").into());
    }
    Ok(parse(&out))
}

/// The packages kept for new accounts, asked again once the installed apps are gone: removing an app for all accounts mostly
/// takes its copy along, and Windows then answers "cannot find the path" for it. None = Windows did not say.
pub(crate) fn provisioned() -> Option<Vec<String>> {
    match ps("Get-AppxProvisionedPackage -Online -ErrorAction Stop | ForEach-Object { $_.PackageName }; '.'", APP_TIME) {
        End::Done(true, out) if out.lines().any(|l| l.trim() == ".") => Some(out.lines().map(|l| l.trim().to_string()).collect()),
        _ => None,
    }
}
