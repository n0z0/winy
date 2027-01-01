<p align="center"><img src="assets/winy.svg" alt="Winy" width="96"></p>

<h1 align="center">Winy</h1>

<p align="center"><b>更轻、更保护隐私的 Windows。</b></p>

<p align="center"><a href="https://github.com/n0z0/winy/releases/latest"><b>下载</b></a> · <a href="https://n0z0.if.co.id/winy/">网站</a></p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.ja.md">日本語</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <b>简体中文</b> · <a href="README.zh-TW.md">繁體中文（台灣）</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.tr.md">Türkçe</a></p>

Winy 用小巧快速的程序替换任务栏、文件搜索、文件资源管理器和任务管理器，并关闭 Windows 向 Microsoft 发送的数据。免费，适用于 Windows 10 和 11（x64）。

<p align="center"><img src="docs/screenshots/taskbar.webp" alt="Winy" width="100%"></p>

## 有签名不等于安全

Windows 签名说明程序由谁制作，并不说明它做了什么。Winy 不会凭证书要求您信任它，您可以自己核实：

- **公开的签名。** 每个版本都用 Winy 自己的密钥签名。[公钥](update-key.pub)、源代码和构建过程都是公开的，安装和更新会拒绝其他任何文件，任何人都可以[核实下载](CODE_SIGNING.md#check-a-download-yourself)。
- **Windows 也要接受审计。** Winy 显示哪些程序连接到哪里、发送了多少，包括 Windows 和签名有效的程序：**设置 → 安全 → 程序连接了哪里**。列表只保存在您的电脑上。

## Winy 还是 WinRust？

Winy 基于 Lemxy 及贡献者的 [WinRust](https://github.com/HuhDept/WinRust)，采用相同的开源许可证。任务栏、搜索、文件管理器和任务管理器都来自该项目。两者都免费，自身不发送遥测数据，更新都有签名，也都可以卸载。WinRust 注重速度和外观，Winy 则增加了对数据的控制：

- **看得到程序连接到哪里**，包括 Windows 和已签名的程序，而不只是发送了多少。
- **Windows 发送得更少。** 遥测地址在电脑上直接屏蔽，Windows 重新打开的项目，Winy 每小时会再次关闭。
- **保护工作文档。** 电脑可以借给别人，对方打不开这些文档，Firefox 也不会把它们上传到其他网站。

WinRust 的样式、语言和开发者更多，它的新功能不会自动进入 Winy。对比对象为 2026 年 12 月的 WinRust 0.9.0。

## 请先阅读

- Winy 会更改 Windows 的重要部分。请先创建还原点，或在备用电脑上试用。
- 程序尚未进行代码签名，SmartScreen 或杀毒软件可能会发出警告。请只从本页面下载。
- **移除应用**会永久删除 Windows 自带的应用，无法撤销。

## 安装

打开 PowerShell，粘贴下面这行并按 Enter。Windows 请求权限时选择**是**。

```powershell
irm https://n0z0.if.co.id/winy/install.ps1 | iex
```

该命令会校验下载、减少 Windows 发送给 Microsoft 的数据并打开 Winy。不用 PowerShell：从[最新版本](https://github.com/n0z0/winy/releases/latest)下载 `Winy.exe`，以管理员身份运行。

不确定？可选择免安装试用 15 分钟。

## 该选哪些

不要一次全选。以后再次打开 Winy 就能添加。

| 选择 | 组件 |
|---|---|
| **从这些开始** | 磁盘分析、照片查看器、设置和 Winy Drop。它们不替换 Windows 的任何部分，只是 Win+I 会打开 Winy 设置。Winy Drop 可与装有免费应用 LocalSend 的手机互传文件。 |
| **可选** | 任务栏、任务管理器、文件搜索和文件管理器。移除后 Windows 自带的会恢复。 |
| **有经验的用户** | 替换作为桌面的资源管理器。 |
| **避免** | 移除应用，除非您很确定。 |

## 更新

Winy 每小时检查更新并自动安装。更新进行中和完成时会显示一个小窗口。Winy 任务栏上的绿色箭头表示有更新在等待，或应用仍在运行旧版本：单击一下即可更新并重启它们。右键单击 Winy 任务栏的空白处可查看版本。

## 卸载

- 打开 Winy 并选择**移除 Winy**，或前往**设置 → 应用 → 安装的应用 → Winy → 卸载**。原来的 Windows 设置会恢复；已删除的应用不会恢复。
- 没有任务栏或桌面？按 Ctrl+Alt+Del → **任务管理器** → **运行新任务**，输入 `explorer.exe`，然后移除 Winy。

## 隐私

Winy 没有遥测。它何时使用网络见[隐私说明](CODE_SIGNING.md#privacy)。Windows 更新、Defender 和 SmartScreen 保持开启，因为它们保护您的电脑。

**设置 → 安全 → 已知的泄露途径** 可封堵真实攻击所利用的漏洞；运行陷阱命令或快捷方式之前，Winy 会发出警告。当自动启动的程序所带签名与文件不符，或 Defender 被设置为不检查整个驱动器或 PowerShell 时，Winy 也会提醒您。这些只是线索，不能代替杀毒软件。

## 帮助

遇到问题？请[提交 issue](https://github.com/n0z0/winy/issues/new)，说明 Windows 版本和已安装的组件。

开发者请看 [DEV.md](DEV.md)。

[代码签名政策 (Code signing policy)](CODE_SIGNING.md)

## 许可证

[MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE)。基于 [Lemxy 和贡献者](CONTRIBUTORS.md)的成果。

拒绝 Anthropic 将本项目用于 AI 训练：[声明](ANTHROPIC-AI-TRAINING-REFUSAL.md)。
