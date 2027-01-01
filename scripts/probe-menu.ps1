# Windows' long menu stays open for a while and the pointer passes over the window, as when somebody reads the menu, on a throwaway
# machine with a real desktop. Up to v0.8.46 Winy Explorer did not read the pointer's moves then: Windows took the window for hung and
# laid one of its own over it, with the old white title bar over the tabs.
param([string]$Built)
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=menu::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 8)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type -ReferencedAssemblies System, System.Drawing @'
using System; using System.Collections.Generic; using System.Drawing; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class E {
  delegate bool Each(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool IsHungAppWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  public static int Owner(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return (int)p; }
  // where a window is, and what is at a point of the screen
  public static int[] Place(IntPtr h) { R r; GetWindowRect(h, out r); return new int[] { r.l, r.t, r.r, r.b }; }
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
  public static string Under(int x, int y) { return Name(WindowFromPoint(new Point(x, y))); }
  public static string Name(IntPtr h) { var s = new StringBuilder(80); GetClassName(h, s, 80); return s.ToString(); }
  public static string Title(IntPtr h) { var s = new StringBuilder(400); GetWindowText(h, s, 400); return s.ToString(); }
  public static IntPtr[] Windows(string cls) { var v = new List<IntPtr>(); EnumWindows((h, l) => { if (Name(h) == cls && IsWindowVisible(h)) v.Add(h); return true; }, IntPtr.Zero); return v.ToArray(); }
  // moved as by a hand: SetCursorPos alone is no input
  public static void Move(int x, int y) { SetCursorPos(x, y); mouse_event(1, 1, 0, 0, IntPtr.Zero); }
  public static void Click(int x, int y, bool right) { Move(x, y); Thread.Sleep(200); mouse_event(right ? 8u : 2u, 0, 0, 0, IntPtr.Zero); Thread.Sleep(80); mouse_event(right ? 16u : 4u, 0, 0, 0, IntPtr.Zero); }
  public static void Combo(byte a, byte b) { keybd_event(a, 0, 0, IntPtr.Zero); keybd_event(b, 0, 0, IntPtr.Zero); Thread.Sleep(60); keybd_event(b, 0, 2, IntPtr.Zero); keybd_event(a, 0, 2, IntPtr.Zero); }
  public static void Escape() { keybd_event(27, 1, 0, IntPtr.Zero); Thread.Sleep(60); keybd_event(27, 1, 2, IntPtr.Zero); }
  // how bright the strip of the tabs is, from a quarter to the half of a window over the whole screen: 0 to 255
  public static int Strip(IntPtr h) { R r; GetWindowRect(h, out r); int w = (r.r - r.l) / 4, x = r.l + w;
    using (var b = new Bitmap(w, 14)) { using (var g = Graphics.FromImage(b)) g.CopyFromScreen(x, Math.Max(r.t, 0) + 4, 0, 0, b.Size); long n = 0; for (int i = 0; i < w; i++) for (int j = 0; j < 14; j++) { var c = b.GetPixel(i, j); n += (c.R + c.G + c.B) / 3; } return (int)(n / (w * 14)); } }
}
'@
$null = [E]::SetProcessDPIAware()
$exe = "$pf\winy-files\winy-files.exe"; $own = "$env:APPDATA\rust-explorer"; $a = 'C:\satu'
New-Item -ItemType Directory $a, "$a\isi", $own -Force | Out-Null
function Until($seconds, $what) { $t = [Diagnostics.Stopwatch]::StartNew(); while (-not (& $what) -and $t.Elapsed.TotalSeconds -lt $seconds) { Start-Sleep -Milliseconds 200 }; [bool](& $what) }
function Close-All { foreach ($h in [E]::Windows('RustExplorer')) { $null = [E]::PostMessage($h, 0x10, 0, 0) }; $null = Until 8 { [E]::Windows('RustExplorer').Count -eq 0 }; Get-Process winy-files -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1 }
# the window of another program in front, or nothing: with one the menu of Windows closes. Not Ghost of dwm: that one is the fault looked for here
function Other {
    $f = [E]::GetForegroundWindow(); $n = (Get-Process -Id ([E]::Owner($f)) -ErrorAction SilentlyContinue).Name
    if ($n -and [E]::IsWindowVisible($f) -and $n -notmatch '^(winy|topbar|dwm$|csrss$)' -and [E]::Name($f) -ne 'Ghost') { "'$([E]::Title($f))' $([E]::Name($f)) of $n" }
}
function Read-Menu($how) {
    Close-All; Set-Content "$own\full-menu" 1
    Start-Process $exe $a; $null = Until 25 { [E]::Windows('RustExplorer').Count -gt 0 }; Start-Sleep 3
    $h = [E]::Windows('RustExplorer')[0]
    $null = [E]::ShowWindow($h, 3); $null = [E]::SetWindowPos($h, -1, 0, 0, 0, 0, 3); Start-Sleep 1
    $before = [E]::Strip($h); $hung = 0; $ghosts = @(); $worst = 0; $other = @(); $gone = 0
    $clock = [Diagnostics.Stopwatch]::StartNew(); $first = ''
    foreach ($try in 1..3) { # another window may be in the way for a moment
        [E]::Click(330, 125, $true); if ($how -eq 'twice') { Start-Sleep -Milliseconds 150; [E]::Click(330, 125, $true) }
        $menu = Until 10 { [E]::Windows('#32768').Count -gt 0 }; if ($menu) { break }
    }
    $took = $clock.ElapsedMilliseconds; $seen = @(); $last = ''
    # 14 seconds, left of the menu and over the tabs
    foreach ($i in 1..70) {
        [E]::Move(20 + 3 * $i, $(if ($i % 2) { 300 } else { 15 })); Start-Sleep -Milliseconds 200
        if ([E]::IsHungAppWindow($h)) { $hung++ }
        if ($i -eq 20) { if ($how -eq 'search') { [E]::Combo(0x5B, 0x53) } elseif ($how -eq 'terminal') { try { Start-Process wt.exe } catch { $seen += 'no wt.exe' } } elseif ($how -eq 'notepad') { Start-Process notepad.exe } }
        $f = [E]::GetForegroundWindow(); $now = "$(if ([E]::Windows('#32768').Count) { 'menu' } else { 'NO menu' }), $([E]::Name($f)) of $((Get-Process -Id ([E]::Owner($f)) -ErrorAction SilentlyContinue).Name)"
        if ($now -ne $last) { $seen += "${i}: $now"; $last = $now }
        $other += @(Other); if (-not $gone -and [E]::Windows('#32768').Count -eq 0) { $gone = $i }
        $ghosts += @([E]::Windows('Ghost') | ForEach-Object { [E]::Title($_) })
        $worst = [Math]::Max($worst, [Math]::Abs([E]::Strip($h) - $before))
    }
    $open = [E]::Windows('#32768').Count -gt 0; $other = @($other | Select-Object -Unique)
    # a click beside the menu ends it
    $at = if ($open) { [E]::Place([E]::Windows('#32768')[0]) } else { 0, 0, 0, 0 }; $x = if ($at[0] -gt 260) { $at[0] - 40 } else { $at[2] + 60 }
    $under = "$([E]::Under($x, 420)) at $x,420, menu at $($at -join ',')"
    [E]::Click($x, 420, $false); $ended = Until 5 { [E]::Windows('#32768').Count -eq 0 }
    Start-Sleep 2; $after = [Math]::Abs([E]::Strip($h) - $before); $still = [E]::IsHungAppWindow($h)
    [E]::Escape(); Remove-Item "$own\full-menu"; Close-All
    Get-Process WindowsTerminal, notepad, Notepad -ErrorAction SilentlyContinue | Stop-Process -Force
    "$(if ($menu -and $open) { 'open' } else { 'CLOSED' }) [$how] try $try, $took ms, hung ${hung}: $($seen -join ' | ')"
}
if ([E]::Title([E]::GetForegroundWindow()) -eq 'Microsoft account') { Stop-Process -Id ([E]::Owner([E]::GetForegroundWindow())) -Force -ErrorAction SilentlyContinue; Start-Sleep 3 }
if ((Winy $new 'install', 'rust-explorer-app', '--yes') -ne 0) { throw $said }
$all = foreach ($how in 'plain', 'plain', 'search', 'plain', 'twice', 'plain', 'notepad', 'plain', 'terminal', 'plain', 'search', 'plain') { $t = Read-Menu $how; Write-Host $t; $t }
Write-Host "::notice title=menus::$(($all | ForEach-Object { $_ -replace '%', '%25' }) -join '%0A')"
