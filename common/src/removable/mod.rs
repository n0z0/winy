//! USB disks and cards that can be taken out, for the bar and Winy Explorer: which there are, and taking one out. Windows is asked
//! (CM_Request_Device_Eject) to flush and release the device; while a program still uses it nothing is removed, and `users` says who.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::{t, tf};
use std::{path::{Component, Path, Prefix}, ptr::{null, null_mut}, time::Duration};
use windows_sys::Win32::{
    Devices::{DeviceAndDriverInstallation::*, Properties::DEVPROPTYPE},
    Foundation::{CloseHandle, DEVPROPKEY, ERROR_NO_MEDIA_IN_DRIVE, ERROR_NOT_READY, GetLastError, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDriveTypeW, GetLogicalDrives, OPEN_EXISTING},
    System::IO::DeviceIoControl,
};
use windows_sys::core::GUID;

mod users;

const DISKS: GUID = GUID::from_u128(0x53f56307_b6bf_11d0_94f2_00a0c91efb8b); // GUID_DEVINTERFACE_DISK
const INSTANCE_ID: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x78c34fc8_104a_4aca_9ea4_524d52996e57), pid: 256 };
const GET_DEVICE_NUMBER: u32 = 0x002D_1080; // IOCTL_STORAGE_GET_DEVICE_NUMBER
const QUERY_PROPERTY: u32 = 0x002D_1400; // IOCTL_STORAGE_QUERY_PROPERTY
const CHECK_MEDIA: u32 = 0x002D_0800; // IOCTL_STORAGE_CHECK_VERIFY2, which needs no right to read
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;
const BUS_USB: u32 = 7;
/// How long to look for the programs that use a disk.
const LOOK: Duration = Duration::from_secs(4);

#[derive(Clone, Debug, PartialEq)]
pub struct Disk {
    number: u32,
    name: String,
    letters: Vec<char>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// The name and the bus in a STORAGE_DEVICE_DESCRIPTOR.
fn descriptor(b: &[u8]) -> Option<(String, u32)> {
    let field = |o: usize| b.get(o..o + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    let part = |o: usize| {
        let at = field(o)? as usize;
        let tail = b.get(at..).filter(|_| at > 0)?;
        let s = String::from_utf8_lossy(&tail[..tail.iter().position(|&c| c == 0).unwrap_or(tail.len())]).trim().to_string();
        (!s.is_empty()).then_some(s)
    };
    let bus = field(28)?;
    Some(([part(12), part(16)].into_iter().flatten().collect::<Vec<_>>().join(" "), bus))
}

/// The drives of one device make one line.
fn join(list: &mut Vec<Disk>, number: u32, name: String, letter: char) {
    match list.iter_mut().find(|d| d.number == number) {
        Some(d) => d.letters.push(letter),
        None => list.push(Disk { number, name, letters: vec![letter] }),
    }
}

/// Opens a device without reading it: enough for both questions, also without administrator rights.
unsafe fn ask(path: &[u16], code: u32, input: &[u8], out: &mut [u8]) -> Option<usize> {
    let h = CreateFileW(path.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut());
    if h == INVALID_HANDLE_VALUE {
        return None;
    }
    let mut got = 0u32;
    let ok = DeviceIoControl(h, code, input.as_ptr().cast(), input.len() as u32, out.as_mut_ptr().cast(), out.len() as u32, &mut got, null_mut());
    CloseHandle(h);
    (ok != 0).then_some(got as usize)
}

/// STORAGE_DEVICE_NUMBER: type, number, partition.
unsafe fn number(path: &[u16]) -> Option<u32> {
    let mut b = [0u8; 12];
    ask(path, GET_DEVICE_NUMBER, &[], &mut b).filter(|&n| n >= 8)?;
    Some(u32::from_le_bytes([b[4], b[5], b[6], b[7]]))
}

/// A reader without a card has a letter too.
unsafe fn empty(path: &[u16]) -> bool {
    unsafe { ask(path, CHECK_MEDIA, &[], &mut []).is_none() && matches!(GetLastError(), ERROR_NOT_READY | ERROR_NO_MEDIA_IN_DRIVE) }
}

/// The disk behind a drive letter, when it can be taken out: (its number, its name).
unsafe fn behind(letter: char) -> Option<(u32, String)> {
    unsafe {
        let kind = GetDriveTypeW(wide(&format!(r"{letter}:\")).as_ptr());
        if !matches!(kind, DRIVE_REMOVABLE | DRIVE_FIXED) {
            return None; // network drives, optical ones
        }
        let path = wide(&format!(r"\\.\{letter}:"));
        let n = number(&path)?;
        let mut b = [0u8; 1024];
        let (name, bus) = ask(&path, QUERY_PROPERTY, &[0; 12], &mut b).and_then(|got| descriptor(&b[..got]))?;
        ((kind == DRIVE_REMOVABLE || bus == BUS_USB) && !empty(&path)).then_some((n, name))
    }
}

fn windows_disk() -> Option<u32> {
    let own = std::env::var("SystemDrive").ok().and_then(|d| d.chars().next()).unwrap_or('C');
    unsafe { number(&wide(&format!(r"\\.\{own}:"))) }
}

/// The disks that can be taken out, never the one Windows runs from.
pub fn disks() -> Vec<Disk> {
    let (mut list, mask, system) = (Vec::new(), unsafe { GetLogicalDrives() }, windows_disk());
    for letter in (0..26u8).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i) as char) {
        if let Some((n, name)) = unsafe { behind(letter) }.filter(|d| Some(d.0) != system) {
            join(&mut list, n, name, letter);
        }
    }
    list
}

/// The letter when `path` is a drive itself, not a folder on it.
fn drive(path: &Path) -> Option<char> {
    let mut parts = path.components();
    let Component::Prefix(p) = parts.next()? else { return None };
    let (Prefix::Disk(b) | Prefix::VerbatimDisk(b)) = p.kind() else { return None };
    parts.all(|c| c == Component::RootDir).then(|| (b as char).to_ascii_uppercase())
}

/// The disk to take out for the drive `path`. Asks about that drive only: a menu waits for it.
pub fn of(path: &Path) -> Option<Disk> {
    let letter = drive(path)?;
    let (n, _) = unsafe { behind(letter) }.filter(|d| Some(d.0) != windows_disk())?;
    disks().into_iter().find(|d| d.number == n)
}

/// The device node of disk `n`.
unsafe fn node(n: u32) -> Option<u32> {
    let mut len = 0u32;
    if CM_Get_Device_Interface_List_SizeW(&mut len, &DISKS, null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
        return None;
    }
    let mut buf = vec![0u16; len as usize];
    if CM_Get_Device_Interface_ListW(&DISKS, null(), buf.as_mut_ptr(), len, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
        return None;
    }
    let path = buf.split(|&c| c == 0).filter(|p| !p.is_empty()).map(|p| p.iter().copied().chain([0]).collect::<Vec<u16>>()).find(|p| number(p) == Some(n))?;
    let (mut id, mut size, mut ty) = ([0u16; 400], 798u32, DEVPROPTYPE::default());
    if CM_Get_Device_Interface_PropertyW(path.as_ptr(), &INSTANCE_ID, &mut ty, id.as_mut_ptr().cast(), &mut size, 0) != CR_SUCCESS {
        return None;
    }
    let mut dev = 0u32;
    (CM_Locate_DevNodeW(&mut dev, id.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS).then_some(dev)
}

/// The disk's parent is the stick, the case or the card reader. With a place for the veto Windows shows no window of its own.
unsafe fn eject(n: u32) -> bool {
    let (Some(disk), mut parent) = (node(n), 0u32) else { return false };
    if CM_Get_Parent(&mut parent, disk, 0) != CR_SUCCESS {
        return false;
    }
    (0..3).any(|i| {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(400)); // the last writes, a virus scan
        }
        let (mut why, mut who) = (0, [0u16; 260]);
        CM_Request_Device_EjectW(parent, &mut why, who.as_mut_ptr(), 260, 0) == CR_SUCCESS && why == 0
    })
}

/// "Word, Winypad", at most three of them.
fn named(users: &[String]) -> String {
    let rest = users.len().saturating_sub(3);
    let list = users.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    if rest > 0 { format!("{list} (+{rest})") } else { list }
}

impl Disk {
    /// "SanDisk Ultra (E:)"
    pub fn label(&self) -> String {
        let letters = self.letters.iter().map(|l| format!("{l}:")).collect::<Vec<_>>().join(", ");
        if self.name.is_empty() { letters } else { format!("{} ({letters})", self.name) }
    }

    /// Whether `path` lies on this disk.
    pub fn holds(&self, path: &Path) -> bool {
        path.ancestors().last().and_then(drive).is_some_and(|l| self.letters.contains(&l))
    }

    /// Takes it out and says how it went, with the programs that still use it. For a thread: this can take some seconds.
    pub fn take_out(&self) -> (bool, String) {
        let name = self.label();
        if unsafe { eject(self.number) } {
            return (true, tf!("Можно извлечь: {}", "You can take it out now: {}", ja: "取り外せます: {}", pt: "Já pode remover: {}", zh: "现在可以拔出：{}", es: "Ya puedes quitarlo: {}", de: "Kann jetzt entfernt werden: {}", fr: "Vous pouvez le retirer : {}", tr: "Artık çıkarabilirsiniz: {}", tw: "現在可以拔除：{}", uk: "Можна вилучити: {}", cs: "Nyní lze odebrat: {}", ko: "이제 제거할 수 있습니다: {}", id: "Sekarang bisa dicabut: {}", name));
        }
        let users = users::of(self.letters.iter().map(|l| format!(r"{l}:\").into()).collect(), LOOK);
        (false, if users.is_empty() {
            tf!("Устройство ещё занято: {}. Закройте файлы и программы, которые его используют", "Still in use: {}. Close the files and programs that use it", ja: "使用中です: {}。使用しているファイルとプログラムを閉じてください", pt: "Ainda em uso: {}. Feche os arquivos e programas que o usam", zh: "仍在使用中：{}。请关闭正在使用它的文件和程序", es: "Sigue en uso: {}. Cierra los archivos y programas que lo usan", de: "Wird noch verwendet: {}. Schließen Sie die Dateien und Programme, die es nutzen", fr: "Encore utilisé : {}. Fermez les fichiers et programmes qui l’utilisent", tr: "Hâlâ kullanımda: {}. Onu kullanan dosya ve programları kapatın", tw: "仍在使用中：{}。請關閉正在使用它的檔案和程式", uk: "Пристрій ще зайнятий: {}. Закрийте файли та програми, які його використовують", cs: "Stále se používá: {}. Zavřete soubory a programy, které jej používají", ko: "아직 사용 중입니다: {}. 사용 중인 파일과 프로그램을 닫으세요", id: "Masih dipakai: {}. Tutup berkas dan program yang memakainya", name)
        } else {
            tf!("{} ещё использует: {}. Закройте эту программу и попробуйте снова", "{} is still used by: {}. Close it and try again", ja: "{} は使用中です: {}。閉じてからもう一度お試しください", pt: "{} ainda está em uso por: {}. Feche-o e tente novamente", zh: "{} 仍被占用：{}。请将其关闭后重试", es: "{} sigue en uso por: {}. Ciérrelo e inténtelo de nuevo", de: "{} wird noch verwendet von: {}. Schließen Sie das Programm und versuchen Sie es erneut", fr: "{} est encore utilisé par : {}. Fermez-le et réessayez", tr: "{} hâlâ kullanımda: {}. Kapatıp yeniden deneyin", tw: "{} 仍被佔用：{}。請將其關閉後再試一次", uk: "{} ще використовує: {}. Закрийте цю програму і спробуйте ще раз", cs: "{} stále používá: {}. Zavřete ho a zkuste to znovu", ko: "{}을(를) 아직 사용 중입니다: {}. 닫은 후 다시 시도하세요", id: "{} masih dipakai oleh: {}. Tutup dulu programnya, lalu coba lagi", name, named(&users))
        })
    }
}

pub fn title() -> &'static str {
    t!("Безопасное извлечение", "Safely remove", ja: "安全な取り外し", pt: "Remover com segurança", zh: "安全移除", es: "Quitar de forma segura", de: "Sicher entfernen", fr: "Retirer en toute sécurité", tr: "Güvenle kaldır", tw: "安全移除", uk: "Безпечне вилучення", cs: "Bezpečně odebrat", ko: "안전하게 제거", id: "Lepas dengan aman")
}

pub fn nothing() -> &'static str {
    t!("Нет дисков, которые можно извлечь", "Nothing to remove", ja: "取り外せるデバイスはありません", pt: "Nada para remover", zh: "没有可移除的设备", es: "Nada que quitar", de: "Nichts zu entfernen", fr: "Rien à retirer", tr: "Kaldırılacak bir şey yok", tw: "沒有可移除的裝置", uk: "Немає дисків для вилучення", cs: "Není co odebrat", ko: "제거할 장치가 없습니다", id: "Tidak ada yang perlu dilepas")
}

/// Said at once after the click, until `take_out` is done.
pub fn working() -> &'static str {
    t!("Проверяю, можно ли извлечь…", "Checking whether it can be taken out…", ja: "取り外せるか確認しています…", pt: "Verificando se pode ser removido…", zh: "正在检查是否可以拔出…", es: "Comprobando si se puede quitar…", de: "Es wird geprüft, ob es entfernt werden kann…", fr: "Vérification avant retrait…", tr: "Çıkarılabilir mi diye bakılıyor…", tw: "正在檢查是否可以拔除…", uk: "Перевіряю, чи можна вилучити…", cs: "Zjišťuje se, zda lze odebrat…", ko: "제거할 수 있는지 확인하는 중…", id: "Memeriksa apakah sudah bisa dicabut…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_descriptor_gives_the_name_and_the_bus() {
        let mut b = vec![0u8; 36];
        (b[12], b[16], b[28]) = (36, 45, 7);
        b.extend(b"SanDisk \0Ultra   \0");
        assert_eq!(descriptor(&b), Some(("SanDisk Ultra".into(), BUS_USB)));
        b[12] = 0; // no vendor
        assert_eq!(descriptor(&b).unwrap().0, "Ultra");
        b[16] = 250; // past the end
        assert_eq!(descriptor(&b).unwrap().0, "");
        assert_eq!(descriptor(&b[..20]), None);
    }

    #[test]
    fn drives_of_one_device_share_a_line() {
        let mut v = vec![];
        join(&mut v, 2, "Stick".into(), 'E');
        join(&mut v, 3, String::new(), 'F');
        join(&mut v, 2, "Stick".into(), 'G');
        assert_eq!(v.iter().map(Disk::label).collect::<Vec<_>>(), ["Stick (E:, G:)", "F:"]);
    }

    #[test]
    fn the_windows_drive_is_never_offered() {
        let own = std::env::var("SystemDrive").unwrap_or("C:".into()).chars().next().unwrap();
        assert!(disks().iter().all(|d| !d.letters.contains(&own)));
    }

    #[test]
    fn only_a_drive_itself_is_offered_for_removal() {
        assert_eq!(drive(Path::new(r"e:\")), Some('E'));
        for no in [r"E:\photos", r"\\server\share", "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", ""] {
            assert_eq!(drive(Path::new(no)), None, "{no}");
        }
        let d = Disk { number: 2, name: String::new(), letters: vec!['E', 'G'] };
        assert!(d.holds(Path::new(r"G:\a\b.txt")) && d.holds(Path::new(r"e:\")) && !d.holds(Path::new(r"C:\a")));
    }

    #[test]
    fn at_most_three_programs_are_named() {
        let v: Vec<String> = ["Word", "Excel", "Winypad", "VLC", "GIMP"].map(String::from).into();
        assert_eq!((named(&v[..1]), named(&v)), ("Word".into(), "Word, Excel, Winypad (+2)".into()));
    }
}
