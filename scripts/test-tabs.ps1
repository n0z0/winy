# Folders open as tabs of one window, on a throwaway machine with a real desktop: the second folder does not make a second window, a
# folder that is open comes to the front, a window of its own can still be had, and the tabs come back after an update. And the tabs
# stay to be seen while Windows' long menu is open: until 0.8.38 its old white title bar lay over them. A click brings a tab to the
# front, however many there are: until 0.8.51 it closed a narrow one, by a cross that was not to be seen. The same is tried in the last
# release, and noted.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=tabs::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 8)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type -ReferencedAssemblies System, System.Drawing @'
using System; using System.Collections.Generic; using System.Drawing; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class E {
  delegate bool Each(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool r);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  public static int Owner(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return (int)p; }
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  public static IntPtr[] Windows(string cls) { var v = new List<IntPtr>(); EnumWindows((h, l) => { var s = new StringBuilder(80); GetClassName(h, s, 80); if (s.ToString() == cls && IsWindowVisible(h)) v.Add(h); return true; }, IntPtr.Zero); return v.ToArray(); }
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
  // the place of the window, and what is at that point of the screen
  public static string Under(int x, int y) { var h = WindowFromPoint(new Point(x, y)); var s = new StringBuilder(80); GetClassName(h, s, 80); R r; GetWindowRect(h, out r); return s + " at " + r.l + "," + r.t + "," + r.r + "," + r.b; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct C { public uint style; public Proc proc; public int a, b; public IntPtr inst, icon, cur, bg; public string menu, name; }
  delegate IntPtr Proc(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref C c);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(int ex, string cls, string t, uint style, int x, int y, int w, int hh, IntPtr p, IntPtr m, IntPtr i, IntPtr z);
  [DllImport("user32.dll")] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] struct M { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y, z; }
  [DllImport("user32.dll")] static extern int GetMessageW(out M m, IntPtr h, uint a, uint b);
  [DllImport("user32.dll")] static extern IntPtr DispatchMessageW(ref M m);
  static Proc keep; static int deafAnswer; // the class keeps its first procedure: the answer may change
  // a window as Winy Explorer's that says it has the folder and never gets to it
  public static void Deaf(int answer) { deafAnswer = answer; var t = new Thread(() => {
    if (keep == null) { keep = (h, m, w, l) => m == 0x4A ? (IntPtr)deafAnswer : DefWindowProcW(h, m, w, l); var c = new C { proc = keep, name = "RustExplorer" }; RegisterClassW(ref c); }
    CreateWindowExW(8, "RustExplorer", "deaf", 0x10CF0000, 500, 400, 300, 200, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
    M g; while (GetMessageW(out g, IntPtr.Zero, 0, 0) > 0) DispatchMessageW(ref g); }); t.IsBackground = true; t.Start(); }
  public static string Title(IntPtr h) { var s = new StringBuilder(400); GetWindowText(h, s, 400); return s.ToString(); }
  public static void RightClick(int x, int y) { SetCursorPos(x, y); Thread.Sleep(200); mouse_event(8, 0, 0, 0, IntPtr.Zero); Thread.Sleep(80); mouse_event(16, 0, 0, 0, IntPtr.Zero); }
  // Windows tells the window to draw its old title bar, the ways it does by itself
  public static void Provoke(IntPtr h) { SendMessage(h, 0x86, IntPtr.Zero, IntPtr.Zero); SendMessage(h, 0xAE, IntPtr.Zero, IntPtr.Zero); Thread.Sleep(300); }
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref Point p);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr after, string cls, string t);
  public static int Wide(IntPtr h) { R r; GetClientRect(h, out r); return r.r; }
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  // what stood in the way of the last click. Never into another window: a click into a console stops what writes to it
  public static string Way = "";
  static bool Mine(IntPtr h, Point p) { bool ok = GetAncestor(WindowFromPoint(p), 2) == h; Way = ok ? "" : " (not clicked: " + Under(p.X, p.Y) + " is there)"; return ok; }
  // the mouse at a point of the window: a click, or with `notches` the wheel
  public static void Mouse(IntPtr h, int x, int y, int notches) { var p = new Point(x, y); ClientToScreen(h, ref p); SetCursorPos(p.X - 3, p.Y); Thread.Sleep(50); SetCursorPos(p.X, p.Y); Thread.Sleep(200); if (!Mine(h, p)) return;
    if (notches != 0) { mouse_event(0x800, 0, 0, (uint)(notches * 120), IntPtr.Zero); return; } mouse_event(2, 0, 0, 0, IntPtr.Zero); Thread.Sleep(60); mouse_event(4, 0, 0, 0, IntPtr.Zero); }
  public static void Away() { SetCursorPos(2, 2); Thread.Sleep(300); }
  // a click that slips from one point to another before the button is let go
  public static void Slip(IntPtr h, int x, int y, int toY) { var p = new Point(x, y); ClientToScreen(h, ref p); SetCursorPos(p.X, p.Y); Thread.Sleep(200); if (!Mine(h, p)) return; mouse_event(2, 0, 0, 0, IntPtr.Zero); Thread.Sleep(60);
    for (int i = y; i <= toY; i++) { SetCursorPos(p.X, p.Y + i - y); Thread.Sleep(10); } mouse_event(4, 0, 0, 0, IntPtr.Zero); }
  public static void Keys(byte with, params byte[] keys) { if (with != 0) keybd_event(with, 0, 0, IntPtr.Zero); foreach (var k in keys) { keybd_event(k, 0, 0, IntPtr.Zero); Thread.Sleep(40); keybd_event(k, 0, 2, IntPtr.Zero); Thread.Sleep(40); } if (with != 0) keybd_event(with, 0, 2, IntPtr.Zero); }
  // how many rows the file list shows
  public static int Rows(IntPtr h) { int n = -1; for (var c = FindWindowExW(h, IntPtr.Zero, "SysListView32", null); c != IntPtr.Zero; c = FindWindowExW(h, c, "SysListView32", null)) if (IsWindowVisible(c)) n = (int)SendMessage(c, 0x1004, IntPtr.Zero, IntPtr.Zero); return n; }
  public static void Escape() { keybd_event(27, 1, 0, IntPtr.Zero); Thread.Sleep(60); keybd_event(27, 1, 2, IntPtr.Zero); }
  // how bright the strip of the tabs is, right of the first tab and left of the buttons: 0 to 255
  public static int Strip(IntPtr h) { R r; GetWindowRect(h, out r); int w = (r.r - r.l) / 4, x = r.l + (r.r - r.l) / 2;
    using (var b = new Bitmap(w, 14)) { using (var g = Graphics.FromImage(b)) g.CopyFromScreen(x, Math.Max(r.t, 0) + 6, 0, 0, b.Size); long n = 0; for (int i = 0; i < w; i++) for (int j = 0; j < 14; j++) { var c = b.GetPixel(i, j); n += (c.R + c.G + c.B) / 3; } return (int)(n / (w * 14)); } }
}
'@
$null = [E]::SetProcessDPIAware()
$exe = "$pf\winy-files\winy-files.exe"; $own = "$env:APPDATA\rust-explorer"
$a, $b, $c = 'C:\satu', 'C:\dua', 'C:\tiga'
New-Item -ItemType Directory $a, $b, $c, "$a\isi", $own -Force | Out-Null
function Until($seconds, $what) { $t = [Diagnostics.Stopwatch]::StartNew(); while (-not (& $what) -and $t.Elapsed.TotalSeconds -lt $seconds) { Start-Sleep -Milliseconds 200 }; [bool](& $what) }
function Titles { @([E]::Windows('RustExplorer') | ForEach-Object { [E]::Title($_) }) -join ' | ' }
function Seen { "windows: $(Titles); in front: $([E]::Title([E]::GetForegroundWindow())); running: $(@(Get-Process winy-files -ErrorAction SilentlyContinue).Count)" }
function Close-All { foreach ($h in [E]::Windows('RustExplorer')) { $null = [E]::PostMessage($h, 0x10, 0, 0) }; $null = Until 10 { [E]::Windows('RustExplorer').Count -eq 0 }; Start-Sleep 1 }
# what the window writes down when an update closes it
function Tabs($h) { Remove-Item "$own\tabs-to-open" -ErrorAction SilentlyContinue; $null = [E]::SendMessage($h, 0x16, 1, 1); @(Get-Content "$own\tabs-to-open" -Encoding UTF8 -ErrorAction SilentlyContinue) }
# How bright the strip of the tabs is: before, when Windows is asked for its old title bar, and under the long menu. In front of
# everything, as a new Windows 11 may show a window of its own.
function Under-Menu([bool]$whole) {
    Close-All; Set-Content "$own\full-menu" 1
    Start-Process $exe $a; $null = Until 25 { [E]::Windows('RustExplorer').Count -gt 0 }; Start-Sleep 3
    $h = [E]::Windows('RustExplorer')[0]
    $null = [E]::ShowWindow($h, 9); $null = [E]::MoveWindow($h, 40, 40, 900, 560, $true) # it comes back as large as it was closed
    if ($whole) { $null = [E]::ShowWindow($h, 3) }
    $null = [E]::SetWindowPos($h, -1, 0, 0, 0, 0, 3); Start-Sleep 1
    $before = [E]::Strip($h); $seen = Seen
    [E]::Provoke($h); $provoked = [E]::Strip($h)
    $at = if ($whole) { 0 } else { 40 }
    $under = [E]::Under($at + 330, $at + 125)
    [E]::RightClick($at + 330, $at + 125)
    $menu = Until 15 { [E]::Windows('#32768').Count -gt 0 }; Start-Sleep 1
    $during = [E]::Strip($h)
    [E]::Escape(); Start-Sleep 1; [E]::Escape(); Start-Sleep 1
    Remove-Item "$own\full-menu"; Close-All
    @{ menu = $menu; worst = [Math]::Max([Math]::Abs($provoked - $before), [Math]::Abs($during - $before)); text = "$(if ($whole) { 'whole screen' } else { 'window' }): $before before, $provoked when provoked, $during under the menu; menu $menu, clicked on $under; $seen" }
}

# a window with these folders as tabs, the last one in front: as after an update
$many = 1..30 | ForEach-Object { 'C:\banyak\map{0:00}' -f $_ }
New-Item -ItemType Directory $many -Force | Out-Null
Start-Service LanmanServer; New-SmbShare -Name banyak -Path C:\banyak -FullAccess Everyone | Out-Null # the same folders in the network
function With-Tabs([string[]]$dirs) {
    Close-All
    Set-Content "$own\tabs-to-open" @($dirs | ForEach-Object { "$(if ($_ -eq $dirs[-1]) { '*' } else { ' ' })$_" }) -Encoding ascii
    Start-Process $exe $dirs[-1]; $null = Until 25 { (Titles) -eq $dirs[-1] }
    $h = [E]::Windows('RustExplorer')[0]; $null = [E]::ShowWindow($h, 9); $null = [E]::MoveWindow($h, 20, 20, 1000, 600, $true); $null = [E]::SetWindowPos($h, -1, 0, 0, 0, 0, 3); Start-Sleep 1
    Remove-Item "$own\tabs-to-open" -ErrorAction SilentlyContinue; $h
}
# the middle of the k-th tab to be seen of n, and how many can be seen; $least: the narrowest tab of that version
function Spots($h, $n, $least) {
    $room = [E]::Wide($h) - 234; $fit = [Math]::Floor($room / ($least + 4))
    if ($least -gt 44 -and $n -gt $fit) { $room -= 30; $fit = [Math]::Floor($room / ($least + 4)) } else { $fit = $n }
    $w = [Math]::Max($least, [Math]::Min(220, [Math]::Floor($room / $fit) - 4))
    @{ shown = $fit; at = @(0..($fit - 1) | ForEach-Object { [int](12 + $_ * ($w + 4) + $w / 2) }); plus = 12 + $fit * ($w + 4) }
}
# what clicks and keys do with the tabs of the installed version: whether it is right, and what was seen
function Try-Tabs($least) {
    function Is($ok, $text) { @{ ok = [bool]$ok; text = "$text$([E]::Way)" } }
    foreach ($n in 2, 6, 9, 15, 30) {
        $h = With-Tabs $many[0..($n - 1)]; $s = Spots $h $n $least; $k = [int]($n -gt 2); $want = $many[$n - $s.shown + $k]
        [E]::Mouse($h, $s.at[$k], 22, 0); $ok = Until 4 { (Titles) -eq $want }; $left = @(Tabs $h).Count
        Is ($ok -and $left -eq $n) "$n tabs, a click in the middle of '$want': '$(Titles)', $left tabs left"
    }
    $x = [int]($s.at[2] + ($s.at[1] - $s.at[0]) / 2 - 18); $want = $many[$n - $s.shown + 2]
    [E]::Mouse($h, $x, 22, 0); [E]::Mouse($h, $x, 22, 0); $ok = Until 4 { (Titles) -eq $want }; $left = @(Tabs $h).Count
    Is ($ok -and $left -eq $n) "a double click at the right end of '$want': '$(Titles)', $left tabs left"
    [E]::Mouse($h, $s.at[0], 22, 40); Start-Sleep 1; [E]::Mouse($h, $s.at[0], 22, 0)
    Is (Until 4 { (Titles) -eq $many[0] }) "the wheel, then the first of 30 tabs: '$(Titles)'"
    [E]::Mouse($h, $s.plus + 43, 22, 0); $menu = Until 4 { [E]::Windows('#32768').Count -gt 0 }; Start-Sleep 1
    if ($menu) { [E]::Away(); [E]::Keys(0, 0x26, 0x0D) } # Up: the last one
    Is ($menu -and (Until 4 { (Titles) -eq $many[29] })) "the list of all tabs, its last one: menu $menu, '$(Titles)'"

    $h = With-Tabs @($b, $a); $s = Spots $h 2 $least
    [E]::Mouse($h, 785, 62, 0); Start-Sleep 1; [E]::Keys(0x11, 0x09)
    Is (Until 4 { (Titles) -eq $b }) "Ctrl+Tab after a click into the address: '$(Titles)'"
    [E]::Mouse($h, $s.at[1], 22, 0); $null = Until 4 { (Titles) -eq $a }; [E]::Mouse($h, $s.at[0], 22, 0); $null = Until 4 { (Titles) -eq $b }
    [E]::Keys(0x12, 0x25); Start-Sleep 2
    Is ((Titles) -eq $b) "Alt+Left after a change of tabs stays in the tab: '$(Titles)'"
    [E]::Mouse($h, $s.at[1], 22, 0); $null = Until 4 { (Titles) -eq $a }; Start-Sleep 1; $all = [E]::Rows($h)
    foreach ($try in 1, 2) {
        [E]::Keys(0x11, 0x46); Start-Sleep 1; [E]::Keys(0, 0x51, 0x58, 0x51, 0x58, 0x0D); $none = Until 10 { [E]::Rows($h) -eq 0 }; $front = [E]::GetForegroundWindow()
        if ($none -or $front -eq $h) { break } # else Windows 11 opened its search by itself, and that took the keys
        $null = [E]::SetForegroundWindow($h); Start-Sleep 1
    }
    [E]::Mouse($h, $s.at[1], 22, 0)
    Is ($all -gt 0 -and $none -and (Until 4 { [E]::Rows($h) -eq $all })) "$all rows, a search without a hit ($none, try $try, in front '$([E]::Title($front))'), a click on the tab in front: $([E]::Rows($h)) rows"

    $h = With-Tabs @($b, $a); [E]::Slip($h, $s.at[0], 32, 46); Start-Sleep 3
    Is ([E]::Windows('RustExplorer').Count -eq 1 -and (Titles) -eq $b) "a click that slips 10 pixels below the tab: $([E]::Windows('RustExplorer').Count) windows, '$(Titles)'"
    $h = With-Tabs @($b, $a); $null = [E]::ShowWindow($h, 3); Start-Sleep 2; [E]::Mouse($h, (Spots $h 2 $least).at[0], 1, 0)
    Is (Until 4 { (Titles) -eq $b }) "maximized, a click at the edge of the screen above the tab: '$(Titles)'"
    $h = With-Tabs @($b, $a); [E]::Mouse($h, $s.plus + 13, 22, 0); Start-Sleep 2; $new = Titles; $t = @(Tabs $h)
    Is ($t.Count -eq 3 -and $new -notin $a, $b) "the plus: $($t.Count) tabs, '$new'"

    New-Item -ItemType Directory $many[2] -Force | Out-Null
    $h = With-Tabs @($many[2], $a, $b); $s = Spots $h 3 $least; Remove-Item $many[2] -Recurse -Force
    [E]::Mouse($h, $s.at[0], 22, 0); $up = Until 4 { (Titles) -eq 'C:\banyak' }; $seen = Titles; [E]::Mouse($h, $s.at[1], 22, 0)
    $ok = Until 4 { (Titles) -eq $a }; $t = Tabs $h
    Is ($up -and $ok -and ($t -join ',') -eq " C:\banyak,*$a, $b") "a tab whose folder is gone: '$seen', then another: '$(Titles)', $($t -join ',')"

    $far = '\\localhost\banyak\map04'; $deep = '\\localhost\banyak\map05\deep'; New-Item -ItemType Directory $deep -Force | Out-Null
    $h = With-Tabs @($far, $deep, $a); $s = Spots $h 3 $least; Remove-Item $deep -Recurse -Force
    [E]::Mouse($h, $s.at[0], 22, 0); Is (Until 10 { (Titles) -eq $far }) "a tab on a folder in the network: '$(Titles)'"
    [E]::Mouse($h, $s.at[1], 22, 0); Is (Until 10 { (Titles) -eq '\\localhost\banyak\map05' }) "one in the network whose folder is gone: '$(Titles)'"
    if ($least -gt 44) { # the versions before hang until Windows gives up
        $h = With-Tabs @('\\192.0.2.1\none\here', $b, $a); [E]::Mouse($h, $s.at[2], 22, 0); Start-Sleep 1; [E]::Keys(0x11, 0x09, 0x09)
        Is (Until 4 { (Titles) -eq $b }) "Ctrl+Tab past a tab whose server is away: '$(Titles)'"
    }
    New-Item -ItemType Directory $many[2] -Force | Out-Null; Close-All; Remove-Item "$own\tabs-to-open" -ErrorAction SilentlyContinue
}

# a new Windows 11 asks for an account, over everything
if ([E]::Title([E]::GetForegroundWindow()) -eq 'Microsoft account') {
    $p = Get-Process -Id ([E]::Owner([E]::GetForegroundWindow())); Stop-Process $p -Force -ErrorAction SilentlyContinue; Start-Sleep 3
    Write-Host "::notice title=account::it was asked for by $($p.Name); in front now: $([E]::Title([E]::GetForegroundWindow()))"
}

Write-Host '== the last release'
$last = Latest-Release; $old = Join-Path $tmp 'before.exe'
Invoke-WebRequest "https://github.com/n0z0/winy/releases/download/$last/Winy.exe" -OutFile $old -UseBasicParsing
if ((Winy $old 'install', 'rust-explorer-app', '--yes') -ne 0) { throw $said }
$m = foreach ($w in $false, $true) { (Under-Menu $w).text }
Write-Host "::notice title=tabs in ${last}::$(@(Try-Tabs 44 | ForEach-Object { "$(if ($_.ok) { 'right' } else { 'WRONG' }): $($_.text)" }) -join '%0A')"
Write-Host "::notice title=title bar in ${last}::$($m -join '%0A')"

# $answer: what a window of that version says when it was given a folder
function Beside-Deaf($answer) {
    Close-All; [E]::Deaf($answer); $null = Until 10 { (Titles) -match 'deaf' }
    Start-Process $exe $b; $shown = Until 12 { (Titles) -match 'dua' }; $text = "shown $shown; $(Seen)"
    Close-All; Get-Process winy-files -ErrorAction SilentlyContinue | Stop-Process -Force
    @{ shown = $shown; text = $text }
}
Write-Host "::notice title=a window that never gets to the folder, ${last}::$((Beside-Deaf 1).text)"

Write-Host '== the title bar'
if ((Winy $new 'update', 'rust-explorer-app', '--yes') -ne 0) { throw $said } # install leaves alone what is there
$built = "$root\payload\winy-explorer.exe"
if ((Get-FileHash $exe).Hash -ne (Get-FileHash $built).Hash) { throw "$exe is not the one of this build" }
foreach ($w in $false, $true) {
    $m = Under-Menu $w
    Check $m.menu "the long menu opens; $($m.text)"
    Check ($m.worst -lt 25) "the tabs stay to be seen; $($m.text)"
    Write-Host "::notice title=title bar now::$($m.text)"
}

Write-Host '== clicks and keys'
$seen = @(Try-Tabs 76); foreach ($r in $seen) { Check $r.ok $r.text }
Check ($seen.Count -eq 18) "all of it was tried: $($seen.Count)"
Write-Host "::notice title=tabs now::$($seen.text -join '%0A')"

Write-Host '== a window that never gets to the folder'
$m = Beside-Deaf 2; Check $m.shown "the folder has a window of its own; $($m.text)"
Write-Host "::notice title=a window that never gets to the folder, now::$($m.text)"

Write-Host '== one window'
Start-Process $exe $a; Check (Until 25 { (Titles) -eq $a }) "the first folder: $(Seen)"
Start-Process $exe $b; $same = Until 15 { (Titles) -eq $b }
if (-not $same -and (Titles) -match 'dua') {
    # seen in 3 of some 20 runs in Windows 11, cause unknown: the window stops taking messages. The folder is there; what the window does is noted
    $state = @(Get-Process winy-files | ForEach-Object { "$($_.Id) answers $($_.Responding) '$($_.MainWindowTitle)': $(@($_.Threads | ForEach-Object { "$($_.ThreadState)/$(try { $_.WaitReason } catch { '-' })" }) -join ' ')" }) -join '%0A'
    Write-Host "::warning title=the first window took no messages::$(Seen)%0A$state"
    Get-Process winy-files | Stop-Process -Force; Start-Sleep 2; Remove-Item "$own\tabs-to-open" -ErrorAction SilentlyContinue
    Start-Process $exe $a; $null = Until 25 { (Titles) -eq $a }; Start-Process $exe $b; $same = Until 15 { (Titles) -eq $b }
}
Check $same "the second is in the same window: $(Seen)"
Start-Process $exe $a; Check (Until 15 { (Titles) -eq $a }) "the first again: $(Titles)"
$h = [E]::Windows('RustExplorer')[0]
$t = Tabs $h; Check (($t -join ',') -eq "*$a, $b") "two tabs, none twice: $($t -join ','); $(Seen)"
Remove-Item "$own\tabs-to-open" -ErrorAction SilentlyContinue
Start-Process $exe "--new-window $c"; Check (Until 15 { [E]::Windows('RustExplorer').Count -eq 2 }) "a window of its own when asked for: $(Titles)"
Close-All

Write-Host '== two at once'
Start-Process $exe $a; Start-Process $exe $b
Start-Sleep 8
Check ([E]::Windows('RustExplorer').Count -eq 1) "one window: $(Titles)"
if ([E]::Windows('RustExplorer').Count) { $t = Tabs ([E]::Windows('RustExplorer')[0]); Check ($t.Count -eq 2) "with both folders: $($t -join ',')" }

Write-Host '== after an update'
Get-Process winy-files -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
Start-Process $exe $c
Check (Until 25 { [E]::Windows('RustExplorer').Count -eq 1 -and (Titles) -in $a, $b }) "the folder that was shown: $(Titles)"
$t = Tabs ([E]::Windows('RustExplorer')[0]); Check ($t.Count -eq 2) "and the other tab: $($t -join ',')"
Remove-Item "$own\tabs-to-open" -ErrorAction SilentlyContinue; Close-All

Write-Host '== switched off'
Set-Content "$own\separate-windows" 1
Start-Process $exe $a; $null = Until 25 { [E]::Windows('RustExplorer').Count -eq 1 }
Start-Process $exe $b; Check (Until 15 { [E]::Windows('RustExplorer').Count -eq 2 }) "each folder has its window: $(Titles)"
Remove-Item "$own\separate-windows"; Close-All
Finish 'folders as tabs'
