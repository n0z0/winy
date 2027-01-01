<p align="center"><img src="assets/winy.svg" alt="Winy" width="96"></p>

<h1 align="center">Winy</h1>

<p align="center"><b>更輕巧、更重視隱私的 Windows。</b></p>

<p align="center"><a href="https://github.com/n0z0/winy/releases/latest"><b>下載</b></a> · <a href="https://n0z0.if.co.id/winy/">網站</a></p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.ja.md">日本語</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh.md">简体中文</a> · <b>繁體中文（台灣）</b> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.tr.md">Türkçe</a></p>

Winy 以小巧快速的程式取代工作列、檔案搜尋、檔案總管和工作管理員，並關閉 Windows 傳送給 Microsoft 的資料。免費，適用於 Windows 10 和 11（x64）。

<p align="center"><img src="docs/screenshots/taskbar.webp" alt="Winy" width="100%"></p>

## 有簽章不等於安全

Windows 簽章說明程式由誰製作，並不說明它做了什麼。Winy 不會憑憑證要求您信任它，您可以自行查核：

- **公開的簽章。** 每個版本都以 Winy 自己的金鑰簽署。[公開金鑰](update-key.pub)、原始碼與建置過程都是公開的，安裝與更新會拒絕其他任何檔案，任何人都可以[查核下載](CODE_SIGNING.md#check-a-download-yourself)。
- **Windows 也要接受稽核。** Winy 顯示哪些程式連線到哪裡、傳送了多少，包括 Windows 與簽章有效的程式：**設定 → 安全性 → 程式連線到哪裡**。清單只保存在您的電腦上。

## Winy 還是 WinRust？

Winy 以 Lemxy 與貢獻者的 [WinRust](https://github.com/HuhDept/WinRust) 為基礎，採用相同的開放原始碼授權。工作列、搜尋、檔案管理員和工作管理員都來自該專案。兩者都免費，本身不傳送遙測資料，更新都有簽章，也都可以移除。WinRust 著重速度和外觀，Winy 則增加了對資料的控制：

- **看得到程式連線到哪裡**，包括 Windows 和已簽章的程式，而不只是傳送了多少。
- **Windows 傳送得更少。** 遙測位址直接在電腦上封鎖，Windows 重新開啟的項目，Winy 每小時會再次關閉。
- **保護工作文件。** 電腦可以借給別人，對方打不開這些文件，Firefox 也不會把它們上傳到其他網站。

WinRust 的樣式、語言和開發者更多，它的新功能不會自動進入 Winy。比較對象為 2026 年 12 月的 WinRust 0.9.0。

## 請先閱讀

- Winy 會變更 Windows 的重要部分。請先建立還原點，或在備用電腦上試用。
- 程式尚未進行程式碼簽署，SmartScreen 或防毒軟體可能會提出警告。請只從本頁面下載。
- **移除應用程式**會永久刪除 Windows 內建的應用程式，無法復原。

## 安裝

開啟 PowerShell，貼上下面這行並按 Enter。Windows 要求權限時選擇**是**。

```powershell
irm https://n0z0.if.co.id/winy/install.ps1 | iex
```

這個命令會驗證下載、減少 Windows 傳送給 Microsoft 的資料並開啟 Winy。不用 PowerShell：從[最新版本](https://github.com/n0z0/winy/releases/latest)下載 `Winy.exe`，以系統管理員身分執行。

不確定嗎？可選擇免安裝試用 15 分鐘。

## 該選哪些

不要一次全選。之後再次開啟 Winy 就能新增。

| 選擇 | 元件 |
|---|---|
| **從這些開始** | 磁碟分析、相片檢視器、設定和 Winy Drop。它們不取代 Windows 的任何部分，只是 Win+I 會開啟 Winy 設定。Winy Drop 可與裝有免費應用程式 LocalSend 的手機互傳檔案。 |
| **選用** | 工作列、工作管理員、檔案搜尋和檔案管理員。移除後 Windows 內建的會恢復。 |
| **有經驗的使用者** | 取代作為桌面的檔案總管。 |
| **避免** | 移除應用程式，除非您很確定。 |

## 更新

Winy 每小時檢查更新並自動安裝。更新進行中和完成時會顯示一個小視窗。Winy 工作列上的綠色箭頭表示有更新在等待，或應用程式仍在執行舊版本：按一下即可更新並重新啟動。在 Winy 工作列的空白處按一下滑鼠右鍵可查看版本。

## 移除

- 開啟 Winy 並選擇**移除 Winy**，或前往**設定 → 應用程式 → 已安裝的應用程式 → Winy → 解除安裝**。原本的 Windows 設定會恢復；已刪除的應用程式不會恢復。
- 沒有工作列或桌面？按 Ctrl+Alt+Del → **工作管理員** → **執行新工作**，輸入 `explorer.exe`，然後移除 Winy。

## 隱私權

Winy 沒有遙測。它何時使用網路請見[隱私權說明](CODE_SIGNING.md#privacy)。Windows Update、Defender 和 SmartScreen 保持開啟，因為它們保護您的電腦。

**設定 → 安全性 → 已知的外洩途徑** 可封堵真實攻擊所利用的漏洞；執行陷阱命令或捷徑之前，Winy 會發出警告。當自動啟動的程式所帶簽章與檔案不符，或 Defender 被設定為不檢查整個磁碟機或 PowerShell 時，Winy 也會提醒您。這些只是線索，不能取代防毒軟體。

## 協助

遇到問題？請[提交 issue](https://github.com/n0z0/winy/issues/new)，說明 Windows 版本和已安裝的元件。

開發人員請看 [DEV.md](DEV.md)。

[程式碼簽署政策 (Code signing policy)](CODE_SIGNING.md)

## 授權

[MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE)。以 [Lemxy 和貢獻者](CONTRIBUTORS.md)的成果為基礎。

拒絕 Anthropic 將本專案用於 AI 訓練：[聲明](ANTHROPIC-AI-TRAINING-REFUSAL.md)。
