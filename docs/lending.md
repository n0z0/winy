# Lending the PC

Somebody else uses the PC and cannot open the office documents. Internet, printing, downloads and that person's own files work as usual.

1. After an installation Winy asks one question: where are your office documents? Who got this by an update is asked once above the taskbar.
   It can also be answered in **Settings > Security > Lend this PC**, or with a right-click on a folder in Winy Explorer: **Make this an office folder**.
2. To lend the PC, click the mark with a person on the Winy taskbar and choose **Pinjam** on the sign-in screen.
3. To come back, click **Back to my account** in the corner of the screen. Windows asks for your PIN or finger. (Without the button: Win+L,
   then choose your account in the lower left corner.)

## What Winy does

- It makes an ordinary local account named `Pinjam`, without administrator rights and without a password. Where the rules of the PC demand a
  password, Winy makes one and shows it in Settings.
- It closes the office folders to that account with NTFS permissions, every file and folder in them. Your own permissions stay as they are.
- Before the PC is handed over it looks at every file again. If one cannot be closed, the account is not changed and the taskbar says why.
  While lending is set up it looks again every hour.
- **Stop lending** in Settings takes the entries out again and switches the account off. Its files stay. Removing Winy does the same.

Nothing is sent anywhere: not the names of the folders, nor of the files, nor their content.

## Uploads of office documents

In your own account the documents can be read, so they could still be uploaded to a site where everybody can see them. While there are office
folders, Winy also looks at uploads:

- A file from an office folder, or a copy of one anywhere on the PC, does not reach a page on the internet. Every other file does.
- The sites of your office can be named in **Settings > Security > Lend this PC**. They may have the documents.
- It works in **Firefox**, for the file dialog and for dragging, on every edition of Windows. Firefox asks Winy before a page gets a file
  (its policy `ContentAnalysis`) and says "managed by your organization" because of it. Start Firefox again after the first time.
- **Edge and Chrome** take that policy only from a company that manages the PC. There an extension of Winy (`extension/`) asks instead, for files
  that are chosen, dropped or pasted. It is not in their stores yet; until it is, Winy does not check uploads in these browsers, and the
  warning of the upload guard for sites such as Scribd works there as before.
- The extension tells Winy the size of a file, and only when an office file has the same size also some of its content. All of that stays on the PC.
  It does not run in private windows unless you allow it there, and an app of a web site can read a folder that you open for it.
- A copy is found by comparing files of the same size on the PC. No list of files or hashes is kept, and nothing is sent.
- If Winy does not run, Firefox warns before an upload and lets you choose. It does not block.
- Not looked at: files that are pasted into Firefox, text, and files that were changed or packed into an archive.

## Limits

- Only drives with NTFS can keep a folder from an account. exFAT and FAT32 (most USB sticks) cannot, and Winy says so.
- A copy that lies outside the named folders is not closed. Files in your own profile (`C:\Users\<you>`) cannot be read by an ordinary account anyway.
- Somebody who is an administrator of the PC can read everything. `Pinjam` is not one.
- No program can sign somebody in: after a restart Windows shows its sign-in screen and may want one more click there.
- A company can forbid changing accounts (`HideFastUserSwitching`). The taskbar then says so.

## Command line (as administrator)

`Winy.exe lend on <folder>…`, `lend check` (look at every file again), `lend enter` (what the click on the taskbar does), `lend off`.
