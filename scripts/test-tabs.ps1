# Folders open as tabs of one window, on a throwaway machine with a real desktop: the second folder does not make a second window, a
# folder that is open comes to the front, a window of its own can still be had, and the tabs come back after an update. And the tabs
# stay to be seen while Windows' long menu is open: until 0.8.38 its old white title bar lay over them.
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
