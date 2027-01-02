# Files from one folder of Winy Explorer to another in every way a person does it, and next to what already runs: until 0.8.56 a file
# held over a tab could not be let go on the empty part of the folder that opened, what Windows' long menu had copied was lost when
# another program looked at the clipboard, and with a long delete under way a paste waited for its end without a word.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=files between tabs::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 8)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type -ReferencedAssemblies System, System.Drawing, System.Windows.Forms @'
using System; using System.Collections.Generic; using System.Drawing; using System.Runtime.InteropServices; using System.Text; using System.Threading; using System.Windows.Forms;
public static class E {
  delegate bool Each(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, Each f, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool r);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
  [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr m);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetMenuStringW(IntPtr m, uint i, StringBuilder s, int n, uint f);
  [DllImport("user32.dll")] static extern bool GetMenuItemRect(IntPtr h, IntPtr m, uint i, out R r);
  [DllImport("user32.dll")] public static extern uint GetClipboardSequenceNumber();
  [DllImport("user32.dll")] static extern bool IsClipboardFormatAvailable(uint f);
  [DllImport("user32.dll")] static extern IntPtr GetClipboardOwner();
  [DllImport("user32.dll")] static extern bool OpenClipboard(IntPtr h); [DllImport("user32.dll")] static extern bool CloseClipboard();
  [DllImport("user32.dll")] static extern bool AddClipboardFormatListener(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr after, string cls, string t);
  public static bool Files() { return IsClipboardFormatAvailable(15); }
  public static int Owner(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return (int)p; }
  public static int ClipOwner() { var h = GetClipboardOwner(); return h == IntPtr.Zero ? 0 : Owner(h); }
  public static string Name(IntPtr h) { var s = new StringBuilder(80); GetClassName(h, s, 80); return s.ToString(); }
  public static string Title(IntPtr h) { var s = new StringBuilder(400); GetWindowText(h, s, 400); return s.ToString(); }
  public static string Under(int x, int y) { return Name(WindowFromPoint(new Point(x, y))); }
  public static IntPtr[] Windows(string cls) { var v = new List<IntPtr>(); EnumWindows((h, l) => { if (Name(h) == cls && IsWindowVisible(h)) v.Add(h); return true; }, IntPtr.Zero); return v.ToArray(); }
  // the boxes that stand open, with what they say
  public static string Boxes(int pid) { var v = new List<string>(); EnumWindows((h, l) => { if (IsWindowVisible(h) && Owner(h) == pid && Name(h) != "RustExplorer" && Name(h) != "#32768") { var t = new List<string>(); EnumChildWindows(h, (c, z) => { var s = Title(c); if (s != "") t.Add(s); return true; }, IntPtr.Zero); v.Add(Name(h) + " '" + Title(h) + "' [" + string.Join(" / ", t) + "]"); } return true; }, IntPtr.Zero); return string.Join("; ", v); }
  public static int Rows(IntPtr h) { int n = -1; for (var c = FindWindowExW(h, IntPtr.Zero, "SysListView32", null); c != IntPtr.Zero; c = FindWindowExW(h, c, "SysListView32", null)) if (IsWindowVisible(c)) n = (int)SendMessage(c, 0x1004, IntPtr.Zero, IntPtr.Zero); return n; }
  public static void Move(int x, int y) { SetCursorPos(x, y); mouse_event(1, 1, 0, 0, IntPtr.Zero); }
  public static void Click(int x, int y, bool right) { Move(x, y); Thread.Sleep(150); mouse_event(right ? 8u : 2u, 0, 0, 0, IntPtr.Zero); Thread.Sleep(60); mouse_event(right ? 16u : 4u, 0, 0, 0, IntPtr.Zero); }
  static void Glide(int x, int y, int x2, int y2) { for (int i = 1; i <= 16; i++) { Move(x + (x2 - x) * i / 16, y + (y2 - y) * i / 16); Thread.Sleep(25); } }
  // pulls from one point to another, rests there, and goes on to a third one if there is one; what the window is called after the rest
  public static string Pull(IntPtr h, int x, int y, int x2, int y2, int rest, int x3, int y3) { Move(x, y); Thread.Sleep(200); mouse_event(2, 0, 0, 0, IntPtr.Zero); Thread.Sleep(200); Glide(x, y, x2, y2);
    for (int i = 0; i < rest / 50; i++) { Move(x2 + i % 2, y2); Thread.Sleep(50); } var t = Title(h); if (x3 > 0) { Glide(x2, y2, x3, y3); Thread.Sleep(400); } mouse_event(4, 0, 0, 0, IntPtr.Zero); return t; }
  public static void Keys(byte with, params byte[] keys) { if (with != 0) keybd_event(with, 0, 0, IntPtr.Zero); foreach (var k in keys) { keybd_event(k, 0, 0, IntPtr.Zero); Thread.Sleep(40); keybd_event(k, 0, 2, IntPtr.Zero); Thread.Sleep(40); } if (with != 0) keybd_event(with, 0, 2, IntPtr.Zero); }
  // the rows of the open menu
  public static string[] Menu() { var v = new List<string>(); foreach (var h in Windows("#32768")) { var m = SendMessage(h, 0x1E1, IntPtr.Zero, IntPtr.Zero); int n = GetMenuItemCount(m); for (uint i = 0; i < n; i++) { var s = new StringBuilder(200); GetMenuStringW(m, i, s, 200, 0x400); v.Add(s.ToString().Replace("&", "").Split('\t')[0]); } } return v.ToArray(); }
  public static bool Pick(string row) { foreach (var h in Windows("#32768")) { var m = SendMessage(h, 0x1E1, IntPtr.Zero, IntPtr.Zero); int n = GetMenuItemCount(m); for (uint i = 0; i < n; i++) { var s = new StringBuilder(200); GetMenuStringW(m, i, s, 200, 0x400);
      if (s.ToString().Replace("&", "").Split('\t')[0] == row) { R r; if (!GetMenuItemRect(IntPtr.Zero, m, i, out r)) return false; Click((r.l + r.r) / 2, (r.t + r.b) / 2, false); return true; } } } return false; }
  // a program that looks at the clipboard whenever it changes
  class Reader : Form { public int ms; protected override void OnHandleCreated(EventArgs e) { base.OnHandleCreated(e); AddClipboardFormatListener(Handle); } protected override void SetVisibleCore(bool v) { if (!IsHandleCreated) CreateHandle(); base.SetVisibleCore(false); }
    protected override void WndProc(ref Message m) { if (m.Msg == 0x31D) { if (OpenClipboard(Handle)) { Thread.Sleep(ms); CloseClipboard(); Reads++; } } base.WndProc(ref m); } }
  public static volatile int Reads;
  public static void Read(int ms) { var t = new Thread(() => Application.Run(new Reader { ms = ms })); t.SetApartmentState(ApartmentState.STA); t.IsBackground = true; t.Start(); }
}
'@
$null = [E]::SetProcessDPIAware(); Add-Type -AssemblyName System.Windows.Forms
$exe = "$pf\winy-files\winy-files.exe"; $own = "$env:APPDATA\rust-explorer"; $from, $to, $many = 'C:\asal', 'C:\tujuan', 'C:\banyak'; $all = 3000
New-Item -ItemType Directory $from, $to, $many, $own -Force | Out-Null
function Until($seconds, $what) { $t = [Diagnostics.Stopwatch]::StartNew(); while (-not (& $what) -and $t.Elapsed.TotalSeconds -lt $seconds) { Start-Sleep -Milliseconds 50 }; [bool](& $what) }
if ([E]::Title([E]::GetForegroundWindow()) -eq 'Microsoft account') { Stop-Process -Id ([E]::Owner([E]::GetForegroundWindow())) -Force -ErrorAction SilentlyContinue; Start-Sleep 3 }
if ((Winy $new @('install', 'rust-explorer-app', '--yes')) -ne 0) { throw $said }
foreach ($i in 1..$all) { [IO.File]::WriteAllText("$many\buang$i.txt", "buang $i") }
Set-Content "$own\tabs-to-open" "*$from", " $to", " $many" -Encoding ascii
Start-Process $exe $from; $null = Until 25 { [E]::Windows('RustExplorer').Count -gt 0 }; Start-Sleep 3
$h = [E]::Windows('RustExplorer')[0]; $null = [E]::ShowWindow($h, 9); $null = [E]::MoveWindow($h, 20, 20, 1000, 600, $true); $null = [E]::SetWindowPos($h, -1, 0, 0, 0, 0, 3); Start-Sleep 1
$id = [E]::Owner($h); $x, $row, $empty, $bar_ = 380, 145, 440, 42; $tabs = 142, 366, 590
function Seen { "'$([E]::Title($h))', $([E]::Rows($h)) rows, in front $([E]::Name([E]::GetForegroundWindow())), boxes $([E]::Boxes($id))" }
function Away { foreach ($i in 1..3) { if ([E]::Windows('#32768').Count) { [E]::Keys(0, 0x1B); Start-Sleep -Milliseconds 300 } } }
function Show($k, $dir) { Away; [E]::Click($tabs[$k], $bar_, $false); Until 6 { [E]::Title($h) -eq $dir } }
function Fresh { [E]::Click($x, $empty, $false); [E]::Keys(0, 0x74); Start-Sleep -Milliseconds 700 } # F5
function Menu-At($y) { Away; [E]::Click($x, $y, $true); $null = Until 8 { [E]::Windows('#32768').Count -gt 0 }; Start-Sleep -Milliseconds 400; , @([E]::Menu()) }
function Left { @([IO.Directory]::GetFiles($many)).Count }
function Jobs { @([E]::Windows('RxProgress')).Count }
function Boxes-Away { foreach ($i in 1..3) { if ([E]::Windows('#32770') | Where-Object { [E]::Owner($_) -eq $id }) { [E]::Keys(0, 0x1B); Start-Sleep -Milliseconds 300 } } }
[E]::Read(60) # a program that looks at the clipboard whenever it changes, as clipboard managers and remote desktop do

foreach ($w in 'keys', 'keys, cut', 'Winy''s menu', 'the long menu', 'the long menu, cut', 'let go on the tab', 'held over the tab, then let go on the empty part', 'held over the tab, then let go on a folder') {
    Write-Host "== $w"
    foreach ($n in 1..2) {
        Away; Remove-Item "$from\*", "$to\*" -Recurse -Force -ErrorAction SilentlyContinue; $name = "berkas$n.txt"; Set-Content "$from\$name" "isi $n $w"
        $cut, $long, $drag, $folder = ($w -match 'cut'), ($w -match 'long'), ($w -match 'tab'), ($w -match 'a folder'); $say = ''
        if ($long) { Set-Content "$own\full-menu" 1 } else { Remove-Item "$own\full-menu" -ErrorAction SilentlyContinue }
        $there = "$to\$name"; if ($folder) { New-Item -ItemType Directory "$to\map" | Out-Null; $there = "$to\map\$name" }
        $null = [E]::SetForegroundWindow($h); $null = Show 1 $to; Fresh; $null = Show 0 $from; Fresh
        if ($w -match '^keys') { [E]::Click($x, $row, $false); Start-Sleep -Milliseconds 300; [E]::Keys(0x11, $(if ($cut) { 0x58 } else { 0x43 })); Start-Sleep -Milliseconds 600 }
        elseif ($w -match 'menu') {
            $rows = Menu-At $row; if (($rows -contains 'Show more options') -eq $long) { $say += " the wrong menu: $(($rows | Select-Object -First 9) -join ', ');" }
            if (-not [E]::Pick($(if ($cut) { 'Cut' } else { 'Copy' }))) { $say += ' no such row;' }; Start-Sleep -Milliseconds 900
        } else {
            $open = [E]::Pull($h, $x, $row, $tabs[1], $bar_, $(if ($w -match 'held') { 1500 } else { 300 }), $(if ($w -match 'held') { $x } else { 0 }), $(if ($folder) { $row } else { $empty }))
            if ($w -match 'held' -and $open -ne $to) { $say += " the tab did not open: '$open';" }
        }
        if (-not $drag) {
            $null = Show 1 $to; Start-Sleep -Milliseconds 300
            if ($w -match '^keys') { [E]::Keys(0x11, 0x56) } else { $rows = Menu-At $empty; if (-not [E]::Pick('Paste')) { $say += " no Paste: $(($rows | Select-Object -First 5) -join ', ');" } }
        }
        $moves = $cut -or $drag
        $ok = (Until 8 { (Test-Path $there) -and ((Test-Path "$from\$name") -ne $moves) }); if ($ok) { break }
        $say += " there $(Test-Path $there), still here $(Test-Path "$from\$name"); $(Seen)"; Boxes-Away
    }
    Check $ok "a file comes over: ${w}.$say"
}
Remove-Item "$own\full-menu" -ErrorAction SilentlyContinue
Check ([E]::Reads -gt 4) "another program read the clipboard meanwhile: $([E]::Reads) times"

Write-Host '== next to a long delete'
Boxes-Away; Remove-Item "$from\*", "$to\*" -Recurse -Force -ErrorAction SilentlyContinue; Set-Content "$from\saat hapus.txt" 'isi'
$null = Show 1 $to; Fresh; $null = Show 0 $from; Fresh; $null = Show 2 $many; Fresh
foreach ($try in 1..3) {
    [E]::Click($x, $row, $false); Start-Sleep -Milliseconds 300; [E]::Keys(0x11, 0x41); Start-Sleep -Milliseconds 600; [E]::Keys(0, 0x2E)
    if (Until 6 { (Left) -lt $all -or [E]::Windows('RxProgress').Count }) { break }
}
$t = [Diagnostics.Stopwatch]::StartNew(); $null = Until 5 { Jobs }; $jobs = Jobs
Check ((Left) -gt 500 -and $jobs -eq 1) "a long delete runs and shows it: $(Left) left, $(Seen)"
Check ([E]::GetForegroundWindow() -eq $h) "its window does not take the keyboard: $(Seen)"
$null = Show 0 $from; $rows = Menu-At $row
Check ($rows -contains 'Show more options') "a right click on a file still brings Winy's menu: $(($rows | Select-Object -First 9) -join ', ')"
Check ([E]::Pick('Copy')) 'with Copy in it'; Start-Sleep -Milliseconds 700
$null = Show 1 $to; [E]::Keys(0x11, 0x56); $done = Until 6 { Test-Path "$to\saat hapus.txt" }; $left = Left
Check ($done -and $left -gt 0) "what is pasted comes at once, while $left files are still to be deleted ($([int]$t.Elapsed.TotalSeconds) s): $(Seen)"
Set-Content "$from\pindah.txt" 'isi'; $null = Show 0 $from; Fresh # above the other one
$null = [E]::Pull($h, $x, $row, $tabs[1], $bar_, 300, 0, 0)
$done = Until 6 { (Test-Path "$to\pindah.txt") -and -not (Test-Path "$from\pindah.txt") }; $left = Left
Check ($done -and $left -gt 0) "and so does what is moved, with $left left: $(Seen)"
Check (Until 180 { (Left) -eq 0 }) "the delete comes to its end: $(Left) left, $(Seen)"
Check (Until 10 { (Jobs) -eq 0 }) "and no window of it stays: $(Seen)"

Write-Host '== two that use the same files'
foreach ($i in 1..$all) { [IO.File]::WriteAllText("$many\buang$i.txt", "buang $i") }
Remove-Item "$from\*", "$to\*" -Recurse -Force -ErrorAction SilentlyContinue; $null = Show 2 $many; Fresh
[E]::Click($x, $row, $false); Start-Sleep -Milliseconds 300; [E]::Keys(0x11, 0x41); Start-Sleep -Milliseconds 600; [E]::Keys(0x11, 0x43); Start-Sleep 1
$null = Show 1 $to; [E]::Keys(0x11, 0x56); Start-Sleep -Milliseconds 300; $null = Show 2 $many
[E]::Click($x, $row, $false); [E]::Keys(0x11, 0x41); Start-Sleep -Milliseconds 300; [E]::Keys(0, 0x2E)
$early = 0; $null = Until 240 { $here = Left; $there = @([IO.Directory]::GetFiles($to)).Count; if ($here -lt $all -and $there -lt $all) { $script:early++ }; $here -eq 0 -and $there -eq $all }
$there = @([IO.Directory]::GetFiles($to)).Count
Check ($there -eq $all -and (Left) -eq 0) "copied and then deleted: $there arrived, $(Left) left; $(Seen)"
Check ($early -eq 0) "nothing was deleted before it was copied ($early times seen)"
Check (@([IO.Directory]::GetFiles($to) | Where-Object { [IO.File]::ReadAllText($_) -ne ([IO.Path]::GetFileNameWithoutExtension($_) -replace 'buang', 'buang ') }).Count -eq 0) 'and every file is whole'
Check (Until 10 { (Jobs) -eq 0 }) "no window stays: $(Seen)"

Write-Host '== a move that has to wait, and then a delete for good of where it came from'
New-Item -ItemType Directory "$many\isi" -Force | Out-Null; foreach ($i in 1..$all) { [IO.File]::WriteAllText("$many\isi\buang$i.txt", "buang $i") }
Set-Content "$many\isi\0 pindah.txt" 'jangan hilang'; Remove-Item "$from\*", "$to\*" -Recurse -Force -ErrorAction SilentlyContinue
$null = Show 2 $many; Fresh; [E]::Click($x, $row, $false); Start-Sleep -Milliseconds 300; [E]::Keys(0x11, 0x43); Start-Sleep -Milliseconds 700 # the folder
$null = Show 0 $from; [E]::Keys(0x11, 0x56); $null = Until 5 { Jobs }
# cut by another program, as from any file manager: into the other tab, while the folder is still being copied
$list = New-Object Collections.Specialized.StringCollection; $null = $list.Add("$many\isi\0 pindah.txt"); $data = New-Object Windows.Forms.DataObject
$data.SetFileDropList($list); $data.SetData('Preferred DropEffect', [IO.MemoryStream]::new([byte[]](2, 0, 0, 0))); [Windows.Forms.Clipboard]::SetDataObject($data, $true, 10, 100)
$null = Show 1 $to; [E]::Keys(0x11, 0x56); Start-Sleep -Milliseconds 300
$null = Show 2 $many; [E]::Click($x, $row, $false); Start-Sleep -Milliseconds 300; [E]::Keys(0x10, 0x2E); $asked = Until 6 { [E]::Boxes($id) -match '#32770|OperationStatus' }; $at = Seen; [E]::Keys(0, 0x59) # Yes
Check $asked "a delete for good asks first: $at"
Check (Until 240 { -not (Test-Path "$many\isi") }) "the folder goes: $(Seen)"
Check ((Test-Path "$to\0 pindah.txt") -or (Test-Path "$from\isi\0 pindah.txt")) "the file that was to be moved is not lost: $(Seen)"
Check (Test-Path "$to\0 pindah.txt") "it was moved before the folder went: $(Seen)"
Check (@([IO.Directory]::GetFiles("$from\isi") | Where-Object { $_ -match 'buang' }).Count -eq $all) 'and the copy of the folder is whole'
Boxes-Away; $null = Until 10 { (Jobs) -eq 0 }

Write-Host '== back to the short menu'
Boxes-Away; Remove-Item "$from\*", "$to\*" -Recurse -Force -ErrorAction SilentlyContinue; Set-Content "$from\satu.txt" 'isi'; $null = Show 0 $from; Fresh; Set-Content "$own\full-menu" 1
$rows = Menu-At $row; Check ($rows -contains "Go back to Winy's short menu") "the long menu says how to get rid of it: $(($rows | Select-Object -First 5) -join ', ')"
Check ([E]::Pick("Go back to Winy's short menu")) 'it can be clicked'
$null = Until 8 { [E]::Menu() -contains 'Show more options' }; $rows = @([E]::Menu())
Check ($rows -contains 'Show more options' -and -not (Test-Path "$own\full-menu")) "and the short one comes at once: $(($rows | Select-Object -First 9) -join ', ')"
Away

Write-Host '== nothing to paste'
[Windows.Forms.Clipboard]::SetText('teks'); Start-Sleep -Milliseconds 500; $null = Show 1 $to; [E]::Keys(0x11, 0x56); Start-Sleep 1
Check (-not ([E]::Boxes($id) -match '#32770')) "text on the clipboard brings no error: $(Seen)"
$null = Show 0 $from; [E]::Click($x, $row, $false); Start-Sleep -Milliseconds 300; [E]::Keys(0x11, 0x43); Start-Sleep -Milliseconds 600; Remove-Item "$from\satu.txt"
$null = Show 1 $to; [E]::Keys(0x11, 0x56); $null = Until 6 { [E]::Boxes($id) -match '#32770' }
Check ([E]::Boxes($id) -match 'no longer there') "a file that is gone is named: $(Seen)"; Boxes-Away
Finish 'files between tabs'
