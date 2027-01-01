<p align="center"><img src="assets/winy.svg" alt="Winy" width="96"></p>

<h1 align="center">Winy</h1>

<p align="center"><b>もっと軽く、もっとプライベートな Windows。</b></p>

<p align="center"><a href="https://github.com/n0z0/winy/releases/latest"><b>ダウンロード</b></a> · <a href="https://n0z0.if.co.id/winy/">ウェブサイト</a></p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <b>日本語</b> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文（台灣）</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.tr.md">Türkçe</a></p>

Winy はタスク バー、ファイル検索、エクスプローラー、タスク マネージャーを小さく速いプログラムに置き換え、Windows から Microsoft へのデータ送信をオフにします。無料、Windows 10 / 11 (x64) 用。

<p align="center"><img src="docs/screenshots/taskbar.webp" alt="Winy" width="100%"></p>

## 署名があっても安全とは限りません

Windows の署名が示すのは作成者であり、動作の内容ではありません。Winy は証明書を理由に信頼を求めません。ご自身で確認できます。

- **公開された署名。** すべてのリリースは Winy 独自の鍵で署名されています。[公開鍵](update-key.pub)、ソース、ビルドは公開されており、それ以外のものはインストールも更新も拒否します。[ダウンロードの確認](CODE_SIGNING.md#check-a-download-yourself)は誰でもできます。
- **Windows も監査対象です。** Windows や正しく署名されたプログラムも含め、どのプログラムがどこに接続し、どれだけ送信したかを表示します：**設定 → セキュリティ → プログラムの通信先**。一覧は PC の外に出ません。

## Winy と WinRust の違い

Winy は、Lemxy 氏と協力者による [WinRust](https://github.com/HuhDept/WinRust) を土台に、同じオープンライセンスで作られています。タスクバー、検索、ファイルマネージャー、タスクマネージャーはそこから来ています。どちらも無料で、独自のテレメトリを送らず、更新に署名し、削除できます。WinRust は速さと見た目が中心です。Winy はデータの管理を加えます。

- **プログラムの接続先が見えます。** 送信量だけでなく、Windows や署名済みプログラムの接続先も表示します。
- **Windows の送信が減ります。** テレメトリの宛先を PC 上でブロックし、Windows が再び有効にしたものを 1 時間ごとに無効へ戻します。
- **仕事の文書を守ります。** PC を貸しても相手は文書を開けず、Firefox は他のサイトへアップロードしません。

WinRust のほうがスタイルも言語も開発者も多く、その新機能が Winy に自動で入ることはありません。2026 年 12 月に WinRust 0.9.0 と比較しました。

## はじめにお読みください

- Winy は Windows の重要な部分を変更します。先に復元ポイントを作るか、予備の PC で試してください。
- まだコード署名がないため、SmartScreen やウイルス対策ソフトが警告することがあります。必ずこのページからダウンロードしてください。
- **アプリの削除**は Windows 付属アプリを完全に削除します。元に戻せません。

## インストール

PowerShell を開き、次の行を貼り付けて Enter を押します。Windows に許可を求められたら **はい** を選びます。

```powershell
irm https://n0z0.if.co.id/winy/install.ps1 | iex
```

ダウンロードを検証し、Windows が Microsoft に送る情報を減らして Winy を開きます。PowerShell を使わない場合は、[最新リリース](https://github.com/n0z0/winy/releases/latest)の `Winy.exe` を管理者として実行します。

迷ったら、インストールせずに 15 分間試すモードを選んでください。

## 何を選ぶか

一度にすべてを選ばないでください。あとで Winy を開けば追加できます。

| 選択 | コンポーネント |
|---|---|
| **まずはこれ** | ディスク分析、フォト ビューアー、設定、Winy Drop。Windows の機能は置き換えません (Win+I で Winy の設定が開くだけです)。Winy Drop は、無料アプリ LocalSend を入れたスマートフォンとファイルを送受信します。 |
| **お好みで** | タスク バー、タスク マネージャー、ファイル検索、ファイル マネージャー。外せば Windows のものに戻ります。 |
| **上級者向け** | デスクトップとしてのエクスプローラーの置き換え。 |
| **避ける** | アプリの削除 (確信がある場合を除く)。 |

## 更新

Winy は 1 時間ごとに更新を確認し、自動でインストールします。更新中と完了時に小さなウィンドウが表示されます。Winy のタスク バーの緑の矢印は、更新が待っているか、アプリがまだ古いバージョンで動いていることを示します。1 回のクリックで更新と再起動が済みます。バージョンは Winy のタスク バーの空いている場所を右クリックすると分かります。

## 削除

- Winy を開いて **Winy を削除** を選ぶか、**設定 → アプリ → インストールされているアプリ → Winy → アンインストール** を使います。元の Windows 設定に戻りますが、削除したアプリは戻りません。
- タスク バーやデスクトップが出ないときは、Ctrl+Alt+Del → **タスク マネージャー** → **新しいタスクを実行** で `explorer.exe` を入力し、その後 Winy を削除します。

## プライバシー

Winy にテレメトリはありません。ネットワークを使う場面は[プライバシーの説明](CODE_SIGNING.md#privacy)にあります。Windows Update、Defender、SmartScreen は PC を守るためオンのままです。

**設定 → セキュリティ → 既知の漏えい経路** で、実際の攻撃に使われる穴をふさげます。罠のコマンドやショートカットを実行する前には Winy が警告します。自動で起動するプログラムの署名がファイルと一致しないときや、Defender がドライブ全体や PowerShell を検査しない設定になっているときにも知らせます。これは手がかりであり、ウイルス対策ソフトではありません。

## ヘルプ

問題がありますか? [issue を作成](https://github.com/n0z0/winy/issues/new)し、Windows のバージョンとインストールしたものを書いてください。

開発者の方は [DEV.md](DEV.md) をご覧ください。

[コード署名ポリシー (Code signing policy)](CODE_SIGNING.md)

## ライセンス

[MIT](LICENSE-MIT) または [Apache-2.0](LICENSE-APACHE)。[Lemxy と貢献者](CONTRIBUTORS.md)の成果に基づいています。

Anthropic による本プロジェクトの AI 学習への利用は拒否します: [声明](ANTHROPIC-AI-TRAINING-REFUSAL.md)。
