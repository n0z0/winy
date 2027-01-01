<p align="center"><img src="assets/winy.svg" alt="Winy" width="96"></p>

<h1 align="center">Winy</h1>

<p align="center"><b>A lighter, more private Windows.</b></p>

<p align="center"><a href="https://github.com/n0z0/winy/releases/latest"><b>Download</b></a> · <a href="https://n0z0.if.co.id/winy/">Website</a></p>

<p align="center"><b>English</b> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.ja.md">日本語</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文（台灣）</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.tr.md">Türkçe</a></p>

Winy replaces the taskbar, file search, File Explorer and Task Manager with small, fast programs, and turns off the data Windows sends to Microsoft. Free, for Windows 10 and 11 (x64).

<p align="center"><img src="docs/screenshots/taskbar.webp" alt="Winy" width="100%"></p>

## Signed does not mean safe

A Windows signature says who made a program, not what it does. Winy does not ask for trust because of a certificate. You can check it:

- **An open signature.** Every release is signed with Winy's own key. The [public key](update-key.pub), the source and the build are public, installs and updates refuse everything else, and anybody can [check a download](CODE_SIGNING.md#check-a-download-yourself).
- **Windows is audited too.** Winy shows which programs connect where and how much they send, Windows and correctly signed programs included: **Settings → Security → What programs contact**. The list stays on your PC.

## Winy or WinRust?

Winy is built on [WinRust](https://github.com/HuhDept/WinRust) by Lemxy and its contributors, under the same open licenses. Its taskbar, search, file manager and Task Manager come from there. Both are free, send no telemetry of their own, sign their updates and can be removed again. WinRust is about speed and looks. Winy adds control over your data:

- **You see where programs connect**, Windows and signed programs included, not only how much they send.
- **Windows sends less.** The addresses of its telemetry are blocked on the PC, and every hour Winy switches off again what Windows has switched on.
- **Office documents are guarded.** Somebody else can borrow the PC without being able to open them, and Firefox does not upload them to other sites.

WinRust has more styles, more languages and more people working on it, and its new features do not come to Winy by themselves. Compared with WinRust 0.9.0 in December 2026.

## Read this first

- Winy changes important parts of Windows. Make a restore point first, or try it on a spare PC.
- The program is not code-signed yet, so SmartScreen or your antivirus may warn you. Download it only from this page.
- **Remove apps** deletes bundled Windows apps for good. It cannot be undone.

## Install

Open PowerShell, paste this and press Enter. Choose **Yes** when Windows asks for permission.

```powershell
irm https://n0z0.if.co.id/winy/install.ps1 | iex
```

It checks the download, reduces what Windows sends to Microsoft and opens Winy. Without PowerShell: download `Winy.exe` from the [latest release](https://github.com/n0z0/winy/releases/latest) and run it as administrator.

Not sure? Choose **Try for 15 minutes**: nothing is installed.

## What to choose

Do not pick everything at once. You can add more later by opening Winy again.

| Choice | Components |
|---|---|
| **Start with these** | Disk analysis, photo viewer, Settings and Winy Drop. They replace nothing in Windows, except that Win+I opens Winy Settings. Winy Drop sends files to and from your phone, with the free app LocalSend on it. |
| **Optional** | Taskbar, Task Manager, file search and file manager. Taking them out brings the Windows ones back. |
| **Experienced users** | Replacing Explorer as the desktop. |
| **Avoid** | Remove apps, unless you are sure. |

## Update

Winy looks for updates every hour and installs them by itself. A small window shows when it is updating and when it is done. A green arrow on the Winy taskbar means that an update waits or that apps still run the old version: one click updates and restarts them. To see the version, right-click an empty part of the Winy taskbar.

## Remove

- Open Winy and choose **Remove Winy**, or go to **Settings → Apps → Installed apps → Winy → Uninstall**. The old Windows settings come back; apps deleted with Remove apps do not.
- No taskbar or desktop? Press Ctrl+Alt+Del → **Task Manager** → **Run new task**, type `explorer.exe`, then remove Winy.

## Privacy

Winy has no telemetry. When it uses the network is listed in the [privacy notes](CODE_SIGNING.md#privacy). Windows Update, Defender and SmartScreen stay on, because they keep your PC safe.

**Settings → Security → Known leaks** closes gaps that real attacks use, and Winy warns before a trap command or shortcut runs. It also tells you when something that starts by itself carries a signature that does not match its file, and when Defender was told not to check a whole drive or PowerShell. These are hints, not an antivirus.

## Help

Something is wrong? [Open an issue](https://github.com/n0z0/winy/issues/new) and say which Windows version you have and what you installed.

Developers: see [DEV.md](DEV.md).

[Code signing policy](CODE_SIGNING.md)

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). Based on the work of [Lemxy and contributors](CONTRIBUTORS.md).

Use of this project for AI training by Anthropic is refused: [statement](ANTHROPIC-AI-TRAINING-REFUSAL.md).
