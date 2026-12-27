# The extension for Edge and Chrome

It keeps the documents of your office folders off sites on the internet, together with [Winy](https://n0z0.if.co.id/winy/) on the same PC. Without
Winy it does nothing. What it checks and what not: [lending.md](lending.md#uploads-of-office-documents). Its source: [`extension/`](../extension).

## Privacy

**The extension collects nothing and sends nothing over the internet.**

- When you choose, drop or paste a file, it asks the program `winy-office.exe` on the same PC whether the file may go to the page.
- That program is told the address of the page and the size of the file. Only when an office document has the same size it also gets the content:
  all of a small file, 64 KB of a larger one.
- The program compares, answers and ends. Neither it nor the extension keeps a list of files, pages or answers.
- There is no account, no statistics, no advertising and no code from elsewhere.

Questions: [issues on GitHub](https://github.com/n0z0/winy/issues).

## For the stores

| Question | Answer |
|---|---|
| Single purpose | Keep documents of the user's office folders from being uploaded to other sites. |
| `nativeMessaging` | To ask Winy, on the same PC, whether a file is an office document. A browser does not tell an extension where a file lies. |
| Access to all sites | A file can be uploaded on any site, so the check has to be on every page. It acts only when a file is chosen, dropped or pasted, and does not read the page. |
| Remote code | None. |
| Data | Handled on the PC only: the content of a file and the address of the page, for the one purpose above. Not sold, not passed on, not used for anything else. |
| Privacy policy | `https://github.com/n0z0/winy/blob/main/docs/extension.md` |

Package: the content of `extension/` as a zip with `manifest.json` at its top. Pictures: `docs/screenshots/extension-*.png` (1280 x 800).
After the first upload each store shows the id it gave to the extension: it goes into `BROWSERS` in `common/src/office_check/chromium.rs`, and Winy
answers it, so that those who review it can see it work. When the store has published it, `public` there is set to true. From then on Winy
installs the extension while there are office folders, and takes it away with the last one.

To try it on Windows 10 or 11: install Winy, choose a folder in **Settings > Security > Lend this PC**, install the extension, and choose a file of
that folder on any page with an upload. The page does not get it, and a note says why. Any other file is uploaded as usual.
