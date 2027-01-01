# Gotchas

Things that are not obvious from the code and that cost time or damage a system when missed.

## HKCU inside a packaged (MSIX) app

If your shell runs inside a packaged app (for example the Claude desktop app), everything it starts, even through UAC, writes HKCU
into a private copy of the registry that the real session never sees. This lost Run keys, `ReplaceExplorer` and folder bindings.
HKLM is real.

- Start the installer (`install`, `update`) through `explorer.exe` (a shortcut, or `explorer.exe <bat>`). `scripts\update-plugin.ps1` does that itself.
- `reg query HKCU\...` from such a shell shows the copy, not the truth. To read the real value, run a `.bat` through `explorer.exe`.
- The installer itself runs elevated and may run as another administrator: `src/install/session.rs` finds the real user and writes
  their HKCU through `reg.exe` with the right hive (`i18n::reg::user_args`).

## The installer cannot run its own tests

`plugin-launcher.exe` has `test = false`: its manifest demands admin, so a test exe could not start from a normal shell. Testable
installer logic lives in modules registered as extra `[[test]]` targets in the root `Cargo.toml` (`selection.rs`, `task.rs`,
`install/put.rs`, `update/manifest.rs`, `update/swap.rs`, parts of `install/explorer/`). Such a file may use only `std` and the
`t!`/`tf!` macros. Put new pure logic there, not in a file that pulls in the whole `crate::*`.

## Install code was not run end to end

`src/install/` has not been run in full on a live system. Test one plugin at a time and read the install log
(`%ProgramData%\plugin-launcher\install.log`, UTF-8: `Get-Content -Encoding UTF8`). Success is `<plugin>: updated` or `installed`;
warnings follow `|`. Failure is `ERROR` (`ОШИБКА` in Russian).

## Files of the user and administrator rights

The bar runs with administrator rights and keeps its files in folders that every program of the user may change. A write there with
those rights can be led to any place of the PC by a junction. Use `winy_common::as_user` for them: Windows then checks the place
against the rights of the user, however the path came about. It answers "access denied" when the rights cannot be given up, and
then nothing is written. `%ProgramData%` and `%ProgramFiles%` are not folders of the user: `as_user` does not belong there.

## Replacing running exes

Packages and component ids kept their first names (`rust-explorer`, `rs-shell`); the installed programs are called `winy-...`
today (`payload.txt` maps one to the other). `common/src/renamed.rs` lists the old places, `src/install/moved.rs` moves an
older install, and `scripts/test-renamed.ps1` tries that on a throwaway machine in CI. To rename a program again, add a pair there.

A running exe cannot be overwritten but can be renamed. Update code renames the old one to `<name>.exe.old`, copies the new one
and sweeps leftovers on the next run. New programs start from the next sign-in, reboot or restart by `rs-shell`. Do not "fix" this
with delete-and-copy.

## Starting programs after FreeConsole

A console exe started with a console of its own (a logon task, or `launch::program`) that calls `FreeConsole()` keeps the closed
console handles as its std handles. `Command` hands them to every child, and each start fails with "The handle is invalid"
(os error 6). Clear them once (`detach_console` in `ReShell/src/main.rs`), or give each `Command` null stdio (`quiet` in rs-shell).
Do not drop the error with `let _ =`: log it, or the failure is silent.

A program that a logon task or the bar starts must not be a console exe: Windows opens a black window for it before its first line
runs, and people take that for a virus. Give it `windows_subsystem = "windows"`; if it also has command line switches, call
`winy_common::parent_console()` before they print.

## Never run what hides or replaces the shell

`topbar` hides the taskbar, `rs` replaces Windows Search, `rust-explorer --desktop` takes over the desktop, and `rust-explorer` as the
shell disables `explorer.exe`. Running them to "try a change" changes the user's live session. Use the tests and
`scripts\shot-window.ps1` for the windows that are safe to open.

## One Cargo project lives outside the workspace

`plugins/rust-search` needs `panic = "unwind"` (its service threads must not take the process down). The workspace profile is
`panic = "abort"`. It has its own `target\` and `Cargo.lock`. `vendor/rust-glass` is another project. A workspace-wide
`cargo test` does not cover them: use `scripts\check.ps1`.

## Formatting

Code is hand-formatted and `rustfmt.toml` disables `cargo fmt`. Do not reformat files: match the neighbouring lines. Lints that the
code base accepts are listed in `[workspace.lints.clippy]` in the root `Cargo.toml`.

## Texts and tests

Unit tests expect Russian texts. In code that has tests write `lang!()` / `en!()` instead of `lang()`. New user-visible strings go
through `t!`/`tf!` with all languages. Without `ja:`/`pt:`/`zh:` and the other tags the English text is shown.

## Documentation exists in many languages

`README*.md` and `ROADMAP*.md` have several language versions. Change them together. Benchmarks in the README change only after a new
real measurement (`scripts\bench.ps1`). The note about the unsigned exe and SmartScreen stays until the exe is signed.
