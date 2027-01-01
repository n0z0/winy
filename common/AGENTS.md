# common (`winy-common`)

Code shared by every program and by the installer. Look here before writing a helper: process, registry, service, window, search and
MFT code usually exists. Test with `scripts\check.ps1 -p winy-common`.

Use it with `#[macro_use] extern crate winy_common;` at the crate root.

## Texts

- `t!(ru, en, ja: .., pt: .., zh: .., ..)` is a text in the current language; `tf!` is `format!` with the same arms (checked at compile time).
  A language without its arm shows English.
- Languages: en, ru, ja, pt, zh, cs, es, de, fr, tr, zh-TW (`tw:`), ko, uk, id (Indonesian: complete in the installer, Settings, the taskbar, Winy Explorer and `common`, so a new text there gets its `id:` too). The list is `Lang` in `src/i18n.rs` (re-exported from `src/lib.rs`); the choice is in `%ProgramData%\Winy\lang.txt`.
- `lang!()` and `en!()` return Russian under `cfg!(test)`, so unit tests keep Russian expectations. Use them, not `lang()`, in code that has tests.
- Static tables of texts go through `tables.rs` (keyed by the English text; exempt from ADR-0001 line limits as a lookup data table).

## Modules

| Path under `src/` | What |
|---|---|
| `caption.rs` | tabs in the title bar: the frame and the three window buttons for Explorer, Winypad and Task Manager (Settings has its own copy in `chrome.rs`) |
| `lib.rs`, `i18n.rs` | crate root, i18n macros, `Lang` / `lang.txt` switching, `utf8_console`, `parent_console`, shared small helpers |
| `style/` | UI style (`style.txt`), cache, bar/palette/glass/themes/backdrop/fonts, Windows-looks colours, the 98 / 7 bevels and gloss (`mod.rs`, `storage.rs`, `cache.rs`, `bar.rs`, `palette.rs`, `glass.rs`, `themes.rs`, `backdrop.rs`, `corners.rs`, `fonts.rs`, `windows_looks.rs`, `classic.rs`). `style()` is what this program shows (`own.rs`: rust-explorer can have its own), `bar_style()` what the bar shows |
| `shortcuts/` | centralized keyboard shortcut registry (`%APPDATA%\Winy\shortcuts.txt`), `get`/`cached`/`reload`, conflict checks (`mod.rs`, `catalog.rs`, `store.rs`). Guide: `docs/agents/shortcuts.md` |
| `install/`, `store/` | Winy install/update/stale-copy helpers (`install/{mod,updates,stale}.rs`) and Store package index/install (`store/{mod,index,install}.rs`) |
| `reg.rs`, `startup.rs`, `svc.rs`, `proc.rs` | registry, Run/StartupApproved helpers, services, processes without starting `reg.exe` / `sc.exe` / PowerShell |
| `admin_dir.rs` | folders in `%ProgramData%` that only administrators may write to: for what SYSTEM writes or an elevated program obeys |
| `as_user.rs` | files in the folders of the user, written by a program with administrator rights with the rights of the user |
| `journal.rs` | format of the installer's change journal (old value first); pure, with tests |
| `mft.rs`, `mft_walk.rs`, `mft_runs.rs` | NTFS MFT reader and data-run decoding, directory-walk fallback for ReFS/other file systems (rust-search, wiztree, rs-du) |
| `search/`, `apps/`, `content.rs`, `extract.rs` | rust-search pipe client and exclusion/pin rules (`search/{mod,rules}.rs`), Start Menu / AppsFolder catalog (`apps/{mod,shell}.rs`, feature `apps`), search inside files, text extraction |
| `power_mode.rs` | Windows' power mode (efficiency / balanced / performance), the undocumented overlay calls |
| `launch/`, `settings/`, `power.rs`, `desktop.rs`, `fg.rs`, `place.rs` | shell-less versions of what Explorer normally does (`launch/{mod,paths}.rs`, `settings/{mod,explorer}.rs`) |
| `window_list.rs`, `bar_displays.rs` | which windows and displays the bar and Alt+Tab use (pure rules) |
| `numbers.rs` | commas and percents as typed into the two calculators (wintools, rust-search) |
| `files.rs`, `wallpaper.rs` | file-manager commands subset, age-aware Temp cleaning (`clean_dir`), the desktop wallpaper bitmap |
| `msg.rs` | `msg::next`: GetMessageW for every message loop. Never write `GetMessageW(..) > 0`: a UAC prompt can fail one call and end the program (#1533) |
| `frames.rs` | `frames::next(h, id)`: one `WM_TIMER` after the next screen frame. Use it for animation instead of a 15 / 16 ms `SetTimer` |
| `sensors.rs` | who used the camera, microphone and location, from Windows' own record; first uses |
| `autoruns/` (`mod`, `command`, `sources`, `tasks`, `start`, `mismatch`, `admin`, `gone`), `signature.rs` | everything that starts by itself, how often and with which rights, and what is new in it; switching a scheduled task off and on; the tasks only an administrator may read, listed by the bar for Settings without their arguments; what is gone and who wants to know when it is back; who signed a file, offline, Windows' catalogs included, and whether the signature fits the file (feature `autoruns`) |
| `exclusions.rs` (`gone`), `inside.rs` | what Defender is told not to check and which of it is dangerous (only an administrator can read it); whether a file lies in a folder: never compare paths with `starts_with` |
| `known.rs` | "seen before" lists and on/off files in `%APPDATA%\Winy` |
| `bait.rs`, `bait/encoded.rs` | a hidden command (`powershell -enc ...`) as text: `encoded`, `visible`; trap commands and shortcuts (ClickFix, hidden .lnk lines, icons on strangers' servers): ask `allowed` / `file_allowed` before starting what a person typed or opened |
| `upload_guard.rs` | public upload sites: the user's list, when a window title calls for a warning, the browser block |
| `quiet.rs` | the "Do not disturb" switch shared by the bar and the notification centre |
| `crash.rs` | `log_panics(name)`, first in `main`: writes a panic to `%LOCALAPPDATA%\Winy\<name>-crash.log` |
| `vulkan.rs` | `crashed()`: a Vulkan driver crashed one of our programs before, so rust-glass draws without Vulkan (#1727); notes such a crash in `%LOCALAPPDATA%\Winy\vulkan-crash.txt` |
| `mods.rs` | `.txt` mods (see `mods/README.md`) |
| `screens.rs` | the four screen modes of Win+P: read, set, names |
| `removable/` (`mod`, `users`) | USB disks and cards that can be taken out: the list, taking one out, and which programs still use it |
| `brightness.rs` | brightness of the built-in panel |
| `mem.rs`, `eco.rs`, `audio.rs`, `utf16.rs` | memory lists, efficiency mode, Core Audio (feature `audio`), UTF-16 rules |
| `dwrite/` | shared DirectWrite + Direct2D text rendering and measurement onto GDI DCs (`mod.rs`, `engine.rs`, `render.rs`, feature `dwrite`), with GDI fallback; `draw_runs` for many texts in one pass |

## Rules

- Keep modules free of window and program state: they are used by several exes.
- Logic with no Windows call stays pure and gets a test in the same file.
- A program reads its arguments with `launch::args()`: `std::env::args()` panics on a file name with half a surrogate pair.
- A new public module is added to `src/lib.rs`; a Cargo feature is used only when a dependency is heavy (`audio`, `autoruns`, `dwrite`, `apps`, `radios`).
- Files in %APPDATA%, %LOCALAPPDATA% or the profile are written through `as_user` (`write`, `replace`, `copy`, `remove`, or `as_the_user` around a few file calls): the bar and Task Manager have administrator rights there. Only file calls belong inside, never a program start or COM that opens files by itself. `scripts/check-own-files.py` (CI) finds the places that do not.
- A program that can have administrator rights calls `launch::true_folders()` first in `main`.
