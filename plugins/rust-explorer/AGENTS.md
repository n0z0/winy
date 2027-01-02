# rust-explorer

The file manager, Recycle Bin and desktop. `main.rs` wires modules, re-exports shared state and runs `main()`; `state.rs` holds shared types/TLS state, `wndproc.rs` holds the main window procedure, `wall.rs` paints desktop wallpaper, `main_helpers.rs` holds startup/fullscreen helpers, and `main_tests.rs` holds tests. Test with `scripts\check.ps1 -p rust-explorer`; look at it with `scripts\shot-window.ps1 rust-explorer out.png C:\Windows`.

| Path under `src/` | What |
|---|---|
| `actions/` | open, new, rename, paste, properties and ZIP handling (`mod.rs`, submodules). |
| `appchooser/` | the "Choose an app" window of "Open with…" (#667): search field, handlers + Start menu programs, "Browse…" last. |
| `ask_delete.rs` | the question before files go to the Recycle Bin, switched by Windows' own setting (#1931). |
| `checksum.rs` | "SHA-256 checksum" of one file: progress, result and the comparison with the checksum on the clipboard, in one task dialog on its own thread. |
| `clipcue.rs` | the cue on files waiting on the clipboard (#681): cut = dimmed icon, copy = outline. |
| `desk/` | desktop icon layout, drag-and-drop and Wallpaper Engine host. |
| `desk_alpha/` | Unified Windows 11-style 32-bit ARGB desktop compositor (`mod.rs`, `font.rs`, `label.rs`, `render.rs`, `input.rs`). |
| `desk_icons.rs` | High-DPI desktop shell icon extraction (SHIL_LARGE / EXTRALARGE / JUMBO with GDI+ bicubic scaling) and translucent drag ghost bitmaps. |
| `desk_metrics.rs` | Desktop icon metrics: the icon size, the grid cell and the label font, in DIP. |
| `desktop/` | the desktop: icon options and its background menu. |
| `details/` | the details pane on the right of the list (`mod.rs`, `snapshot.rs`, `layout.rs`, `paint.rs`, `window.rs`). |
| `edits.rs` | the subclassed edit boxes. |
| `exact.rs` | std::fs for files whose name an ordinary path cannot say (`foo.`, `nul`): file jobs use it as `fs`; a row's file is `row_path`, never `dir.join(name)`. |
| `explorer_pins.rs` | Windows Explorer's pinned Quick access folders, read from its `.automaticDestinations-ms` Jump List (`DestList` stream) so a first run can import them (#1109). |
| `finding/` | search, folder sizes, network drives and the pane's "Recent files" (`mod.rs`, `gone.rs`, `net.rs`, `recent.rs`, `scope.rs`, `local.rs`, `sizes.rs`). |
| `folders.rs` | what is remembered about each folder: its sort order and how often it is opened (`folders.txt`). |
| `handlers/` | the big arms of the window procedure. |
| `jobs/` | Background file jobs (`mod.rs`, `walk.rs`, `volume.rs`, `copy.rs`, `by_shell.rs`: what only the shell can do after a wait, `delete.rs`, `archive.rs` packs, `unpack.rs` unpacks ZIP and 7z: straight into the folder or into a new one named after the archive; never over something that is there, one Ctrl+Z takes it back). They run **side by side**: `touch.rs` says which files a job reads, takes and makes; only two that share some take turns (`running.rs`), and the one that waits shows it. What waited is judged again inside its job, which keeps its turn until the files have moved. |
| `layouts/` | desktop icon history, manual checkpoints and undo restore. |
| `listing/` | reading a folder into rows, sorting and grouping them; `reader.rs` reads away from the UI thread (`go` = browse to a folder, the 1.5 s poll), `load` reads at once. |
| `main.rs` | module declarations, re-exports and `fn main()`. |
| `main_helpers.rs` | `namespace_target`, `bin_wanted`, `focus_is_text_input`, `toggle_fullscreen`. |
| `main_tests.rs` | unit tests moved out of `main.rs`. |
| `menu/` | Winy menu drawing on top of native, keyboard-accessible popup menus. |
| `menus/` | the context menus and "open terminal here"; `unpack.rs`: "Extract here" and "Extract to folder". |
| `navigate/` | going to folders, the address bar, tabs and drive names. `choose.rs`: what brings a tab to the front, and what it shows when its folder is gone. `reach.rs`: a folder in the network is asked for on a worker. `onewindow.rs`: a folder opened anywhere becomes a tab of the open window (on by default), and the tabs come back after an update. |
| `newfile/` | "New" submenu: registry ShellNew file types with their icons, plus "Shortcut…" (`shortcut.rs`, #1888) and "New file type…". |
| `openwith.rs` | "Open with…" (#667): Windows' picker when Explorer is the shell, else our own list of the file type's programs (`IAssocHandler`) and "Choose another app…". |
| `ownstyle.rs` | the file manager's own theme (#1426, "Theme" in the View menu): as the bar, as Windows' app mode, or a fixed style. |
| `pins.rs` | Winy Explorer's ordered Quick access list, independent of the Windows Shell's pins. |
| `places.rs` | wallpaper, the saved window place and where the desktop icons may go. |
| `power.rs` | The shut-down box behind Alt+F4 on the desktop (#189). |
| `preview.rs` | A bigger picture next to the pointer while it rests on a picture or a video (#139). |
| `progress/` | Windows 11 style file-operation progress dialog, **one for each job** (`mod.rs`; `place.rs` finds room, `paint.rs`, `panel.rs`). It comes after 0.4 s and never takes the keyboard. |
| `recycle/` | rust-explorer --bin: the Recycle Bin window (reads `$Recycle.Bin\<SID>\$I*`). |
| `rowicons.rs` | the icons of the file list: the general icon at once, a file's own read by a background thread. |
| `sh/` | Shell COM integration: file ops, portable/MTP, clipboard/thumbs, context menu, drag-and-drop (`mod.rs`, `portable.rs`, `fileop.rs`, `rename_sink.rs`, `clip.rs`, `clip_busy.rs`, `menu_util.rs`, `menu.rs`, `drop_util.rs`, `drop.rs`, `tab_drop.rs`). |
| `share/` | Windows share dialog integration. |
| `shellwin.rs` | Makes the file manager findable as a shell window (`SHOpenFolderAndSelectItems`). |
| `slideshow.rs` | Windows' desktop slideshow (`slideshow.ini`, `Desktop Slideshow` key), moved on by a background thread while Explorer is not the shell (#1934). |
| `startup.rs` | the command line and handing a folder to an open window. |
| `state.rs` | shared types (`Row`, `Hist`, `Tab`, `State`), constants (`MENU_*`, `BIN`) and TLS state. |
| `thumbq.rs` | which picture of a folder is made next: on-screen rows first (pure, tested). |
| `ui/` | window look and controls (`mod.rs`, `frame.rs`, `thumb_rename.rs`, `list_draw.rs`, `groups.rs`, `columns.rs`, `marquee.rs`, `list_proc.rs`, `layout.rs`, `tabstrip.rs` (which tabs the bar shows), `paint.rs`, `status.rs`, `tips.rs`, `chrome.rs`, `nav_pins.rs`, `drives.rs`, `nav_layout.rs`, `nav_paint.rs`, `tests.rs`). |
| `undo/` | Ctrl+Z / Ctrl+Y undo and redo of file operations. |
| `viewmode.rs` | the named views (extra large, large, medium, small icons, details) and their menu. |
| `wall.rs` | desktop wallpaper painting. |
| `wndproc.rs` | main window procedure (`proc`). |
| `zipx/` | Our own ZIP engine (`mod.rs`, `huffman.rs`, `deflate.rs`, `inflate.rs`, `write.rs`, `read.rs`, `unpack.rs`; `zone.rs` passes the mark of a download on to what comes out of it). |

`picker/src/` holds the file-only Open dialog: `lib.rs` (public API, `View`, `run`, `open`), `window.rs` (window procedure, layout, controls, navigation, shortcuts), `listing.rs`, `paint.rs` and `main.rs`.

A menu or a message that comes after a wait asks `sh::elsewhere()` first: a menu that opens while another program is in front stays over it, and no key
and no click elsewhere ends it. `scripts/test-menu.ps1` tries that.
