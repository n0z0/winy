# Files from one tab of Winy Explorer to another, every way a person does it: keys, Winy's own menu, the long menu of Windows, let go on
# the other tab, held over it until it opens. LOAD 0: Winy Explorer alone; 1: with the bar and Windows' own clipboard history;
# 2: with a program that reads the clipboard whenever it changes, as clipboard managers and remote desktop do.
param([string]$Built)
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=between tabs::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 8)"; exit 1 }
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
$load = [int]$env:LOAD; $exe = "$pf\winy-files\winy-files.exe"; $own = "$env:APPDATA\rust-explorer"; $from, $to = 'C:\asal', 'C:\tujuan'
New-Item -ItemType Directory $from, $to, $own -Force | Out-Null
function Until($seconds, $what) { $t = [Diagnostics.Stopwatch]::StartNew(); while (-not (& $what) -and $t.Elapsed.TotalSeconds -lt $seconds) { Start-Sleep -Milliseconds 50 }; [bool](& $what) }
if ([E]::Title([E]::GetForegroundWindow()) -eq 'Microsoft account') { Stop-Process -Id ([E]::Owner([E]::GetForegroundWindow())) -Force -ErrorAction SilentlyContinue; Start-Sleep 3 }
$parts = if ($load -eq 1) { 'rust-explorer-app', 'topbar' } else { , 'rust-explorer-app' }
if ((Winy $new (@('install') + $parts + '--yes')) -ne 0) { throw $said }
if ($Built) { Copy-Item $Built $exe -Force }
if ($load -eq 1) {
    New-Item HKCU:\Software\Microsoft\Clipboard -Force | Out-Null; Set-ItemProperty HKCU:\Software\Microsoft\Clipboard EnableClipboardHistory 1 -Type DWord
    Get-Service 'cbdhsvc*' -ErrorAction SilentlyContinue | Start-Service -ErrorAction SilentlyContinue
    $bar = Get-Item "$pf\topbar\topbar.exe"; if (-not (Get-Process topbar -ErrorAction SilentlyContinue)) { Start-Process $bar.FullName }; Start-Sleep 6
    Write-Host "bar $(@(Get-Process topbar -ErrorAction SilentlyContinue).Count), clipboard service $((Get-Service 'cbdhsvc*' -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name) $($_.Status)" }) -join ', ')"
}
if ($load -eq 2) { [E]::Read(60) }

$top = if ($load -eq 1) { 60 } else { 20 } # below the bar
$many = 'C:\hapus'; New-Item -ItemType Directory $many -Force | Out-Null; foreach ($i in 1..3000) { [IO.File]::WriteAllText("$many\buang$i.txt", "buang $i") }
Set-Content "$own\tabs-to-open" "*$from", " $to", " $many" -Encoding ascii
Start-Process $exe $from; $null = Until 25 { [E]::Windows('RustExplorer').Count -gt 0 }; Start-Sleep 3
$h = [E]::Windows('RustExplorer')[0]; $null = [E]::ShowWindow($h, 9); $null = [E]::MoveWindow($h, 20, $top, 1000, 600, $true); $null = [E]::SetWindowPos($h, -1, 0, 0, 0, 0, 3); Start-Sleep 1
$id = [E]::Owner($h)
$x, $row, $empty, $bar_ = 300, ($top + 125), ($top + 420), ($top + 22); $tabs = 142, 366, 590; $grab = 380; Remove-Item "$env:TEMP\rx-drag.log" -ErrorAction SilentlyContinue
function Show($k, $dir) { [E]::Click($tabs[$k], $bar_, $false); Until 4 { [E]::Title($h) -eq $dir } }
function Open-Menu($y) { $t = [Diagnostics.Stopwatch]::StartNew(); [E]::Click($x, $y, $true); $null = Until 8 { [E]::Windows('#32768').Count -gt 0 }; $script:took = $t.ElapsedMilliseconds - 210; Start-Sleep -Milliseconds 400; $script:rows = [E]::Menu(); $rows.Count -gt 0 }
function Clip { try { $f = [Windows.Forms.Clipboard]::GetFileDropList(); "$($f.Count) files" } catch { "cannot be read: $($_.Exception.InnerException.Message)" } }
function Away { foreach ($i in 1..3) { if ([E]::Windows('#32768').Count) { [E]::Keys(0, 0x1B); Start-Sleep -Milliseconds 300 } } }

$ways = 'keys', 'keys cut', 'short menu', 'long menu', 'long menu cut', 'let go on the tab', 'held, then the empty part', 'held, then a row'
$good = @{}; $times = @{}; foreach ($w in $ways) { $good[$w] = 0; $times[$w] = @() }; $notes = [Collections.Generic.List[string]]::new(); $rounds = 5
foreach ($n in 1..$rounds) { foreach ($w in $ways) {
    Away; Remove-Item "$from\*", "$to\*" -Force -ErrorAction SilentlyContinue; $name = "berkas$n-$($ways.IndexOf($w)).txt"; Set-Content "$from\$name" "isi $n $w"
    if ($w -match 'long') { Set-Content "$own\full-menu" 1 } else { Remove-Item "$own\full-menu" -ErrorAction SilentlyContinue }
    $say = @(); $null = [E]::SetForegroundWindow($h)
    if (-not (Show 0 $from)) { $say += "the first tab did not come: '$([E]::Title($h))'" }
    [E]::Click($x, $empty, $false); [E]::Keys(0, 0x74) # F5
    if (-not (Until 5 { [E]::Rows($h) -eq 1 })) { $say += "$([E]::Rows($h)) rows" }; Start-Sleep -Milliseconds 400
    $cut = $w -match 'cut'; $seq = [E]::GetClipboardSequenceNumber()
    switch -regex ($w) {
        '^keys' { [E]::Click($x, $row, $false); Start-Sleep -Milliseconds 300; [E]::Keys(0x11, $(if ($cut) { 0x58 } else { 0x43 })); Start-Sleep -Milliseconds 500 }
        'menu' { $do = if ($cut) { 'Cut' } else { 'Copy' }
            if (Open-Menu $row) { $times[$w] += $took; $kind = if ($rows -contains 'Show more options') { 'Winy' } else { 'Windows' }; if (-not [E]::Pick($do)) { $say += "no row ${do} in: $($rows -join ', ')" } ; if (($kind -eq 'Winy') -ne ($w -match 'short')) { $say += "the menu of $kind" } } else { $say += 'no menu' }
            Start-Sleep -Milliseconds 900 }
        'let go' { $t = [E]::Pull($h, $grab, $row, $tabs[1], $bar_, 300, 0, 0) }
        'held' { if ($w -match 'row') { Set-Content "$to\sudah ada.txt" 'x' }
            $t = [E]::Pull($h, $grab, $row, $tabs[1], $bar_, 1500, $grab, $(if ($w -match 'row') { $row } else { $empty })); if ($t -ne $to) { $say += "the tab did not open while held: '$t'" } }
    }
    if ($w -match '^keys|menu') {
        $say += "clipboard changed $([E]::GetClipboardSequenceNumber() - $seq) times, files $([E]::Files()), owner $([E]::ClipOwner() -eq $id)"
        if (-not (Show 1 $to)) { $say += "the second tab did not come: '$([E]::Title($h))'" }; Start-Sleep -Milliseconds 300
        if ($w -match '^keys') { [E]::Keys(0x11, 0x56) }
        elseif (Open-Menu $empty) { if (-not [E]::Pick('Paste')) { $say += "no Paste in: $(($rows | Select-Object -First 5) -join ', '); the clipboard: $(Clip)" } } else { $say += 'no menu in the other folder' }
    }
    $there = Until 6 { Test-Path "$to\$name" }; $gone = -not (Test-Path "$from\$name"); $moves = $cut -or $w -match 'tab|held'
    if ($moves -and $there -and -not $gone) { $gone = Until 4 { -not (Test-Path "$from\$name") } }
    $ok = $there -and ($gone -eq $moves); if ($ok) { $good[$w]++ }
    $b = [E]::Boxes($id); if ($b -match '#32770|RxProgress|OperationStatus') { $say += "box: $b"; [E]::Keys(0, 0x1B) }
    if (-not $ok) { $notes.Add("$n ${w}: there $there, gone $gone, in front '$([E]::Title([E]::GetForegroundWindow()))' $([E]::Name([E]::GetForegroundWindow())), at the row $([E]::Under($x, $row)); $($say -join '; ')") }
} }
Remove-Item "$own\full-menu" -ErrorAction SilentlyContinue
$log = if (Test-Path "$env:TEMP\rx-drag.log") { ((Get-Content "$env:TEMP\rx-drag.log" | Group-Object | ForEach-Object { "$($_.Count)x $($_.Name)" }) -join '; ') } else { 'no drag began' }
# what the user met: a long delete runs in one tab, a file is copied in another
function Left { @(Get-ChildItem $many -File).Count }
$busy = @()
Away; Remove-Item "$from\*", "$to\*" -Force -ErrorAction SilentlyContinue; Set-Content "$from\saat hapus.txt" 'isi'; Set-Content "$from\saat hapus 2.txt" 'isi'
$null = Show 0 $from; [E]::Click($x, $empty, $false); [E]::Keys(0, 0x74); Start-Sleep 1
$busy += "the tab with many: $(Show 2 $many), $([E]::Rows($h)) rows"; [E]::Click($x, $row, $false); Start-Sleep -Milliseconds 300; [E]::Keys(0x11, 0x41); Start-Sleep -Milliseconds 500; [E]::Keys(0, 0x2E); Start-Sleep 2
$b = [E]::Boxes($id); if ((Left) -eq 3000) { $busy += "box: $b"; [E]::Keys(0, 0x0D); Start-Sleep 2 }
$t = [Diagnostics.Stopwatch]::StartNew(); $busy += "left $(Left), $([E]::Boxes($id))"
$busy += "first tab: $(Show 0 $from)"
if (Open-Menu $row) { $busy += "menu on a file after $took ms: $(if ($rows -contains 'Show more options') { 'Winy' } else { 'Windows' }): $(($rows | Select-Object -First 8) -join ', ')"; $busy += "copy: $([E]::Pick('Copy'))" } else { $busy += 'no menu' }
Start-Sleep -Milliseconds 900; $busy += "files on the clipboard: $([E]::Files()), $(Clip)"; $busy += "second tab: $(Show 1 $to)"
if (Open-Menu $empty) { $busy += "menu on the empty part: $(($rows | Select-Object -First 5) -join ', '), paste: $([E]::Pick('Paste'))" }; $p = $t.Elapsed.TotalSeconds
$null = Until 120 { @(Get-ChildItem $to -File).Count -gt 0 -or (Left) -eq 0 }; $busy += "pasted after $([int]($t.Elapsed.TotalSeconds - $p)) s: $(@(Get-ChildItem $to -File).Count) files there, still to delete $(Left)"
$null = Until 200 { (Left) -eq 0 }; $busy += "the delete ended after $([int]$t.Elapsed.TotalSeconds) s, left $(Left)"; $null = Until 20 { @(Get-ChildItem $to -File).Count -gt 0 }; $busy += "then $(@(Get-ChildItem $to -File).Count) files there; boxes $([E]::Boxes($id))"
$sum = ($ways | ForEach-Object { "$_ $($good[$_])/$rounds$(if ($times[$_]) { " (menu after $((($times[$_] | Sort-Object)[[int]($times[$_].Count / 2)])) ms, at most $(($times[$_] | Measure-Object -Maximum).Maximum))" })" }) -join '%0A'
Write-Host "::notice title=between tabs, load $load::$sum%0Aread by another program $([E]::Reads) times%0A$log%0A$($busy -join '%0A')%0A$((($notes | Select-Object -First 14) -join '%0A'))"
