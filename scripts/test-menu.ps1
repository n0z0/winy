# Windows' long menu stays open for a while and the pointer passes over the window, as when somebody reads the menu, on a throwaway
# machine with a real desktop. Up to v0.8.46 Winy Explorer did not read the pointer's moves then: Windows took the window for hung and
# laid one of its own over it, with the old white title bar over the tabs.
param([string]$Built)
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=menu::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 8)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type -ReferencedAssemblies System, System.Drawing, System.Windows.Forms @'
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
  // a click with the right button, and at once one with the left button into a window of another program
  public static void Twice(int x, int y, int x2, int y2, int wait) { Move(x, y); Thread.Sleep(300); mouse_event(8, 0, 0, 0, IntPtr.Zero); Thread.Sleep(60); mouse_event(16, 0, 0, 0, IntPtr.Zero); Thread.Sleep(wait); SetCursorPos(x2, y2); mouse_event(2, 0, 0, 0, IntPtr.Zero); mouse_event(4, 0, 0, 0, IntPtr.Zero); }
  public static void Window() { var t = new Thread(() => System.Windows.Forms.Application.Run(new System.Windows.Forms.Form { Text = "other work", TopMost = true, StartPosition = System.Windows.Forms.FormStartPosition.Manual, Left = 700, Top = 500, Width = 250, Height = 150 })); t.SetApartmentState(ApartmentState.STA); t.IsBackground = true; t.Start(); }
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
function Read-Menu {
    Close-All; Set-Content "$own\full-menu" 1
    Start-Process $exe $a; $null = Until 25 { [E]::Windows('RustExplorer').Count -gt 0 }; Start-Sleep 3
    $h = [E]::Windows('RustExplorer')[0]
    $null = [E]::ShowWindow($h, 3); $null = [E]::SetWindowPos($h, -1, 0, 0, 0, 0, 3); Start-Sleep 1
    $before = [E]::Strip($h); $hung = 0; $ghosts = @(); $worst = 0; $other = @(); $gone = 0
    foreach ($try in 1..3) { # another window may be in the way for a moment
        [E]::Click(330, 125, $true)
        $menu = Until 10 { [E]::Windows('#32768').Count -gt 0 }; if ($menu) { break }
    }
    # 14 seconds, left of the menu and over the tabs
    foreach ($i in 1..70) {
        [E]::Move(20 + 3 * $i, $(if ($i % 2) { 300 } else { 15 })); Start-Sleep -Milliseconds 200
        if ([E]::IsHungAppWindow($h)) { $hung++ }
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
    @{ menu = $menu -and $open; other = $other.Count; ended = $ended; hung = $hung; ghosts = $ghosts.Count; worst = $worst; after = $after; still = $still
       text = "strip $before, changed by at most $worst, afterwards $after; menu $menu, still open $open, ended by a click $ended on $under; hung in $hung of 70 looks, still $still; Windows' own window $($ghosts.Count) times: $($ghosts | Select-Object -Unique); gone at look $gone; of other programs in front: $(if ($other) { $other -join ', ' } else { 'none' })" }
}
# these machines open a terminal or the search of Windows by themselves. Only a menu that went with such a window in front is opened again
function Read-Alone {
    foreach ($try in 1..3) {
        $r = Read-Menu
        if ($try -eq 3 -or -not $r.other -or $r.hung -or $r.still -or $r.ghosts -or ($r.menu -and $r.ended -and $r.worst -lt 25 -and $r.after -lt 25)) { return $r }
        Write-Host "::warning title=a menu, once more::$($r.text)"
        $n = (Get-Process -Id ([E]::Owner([E]::GetForegroundWindow())) -ErrorAction SilentlyContinue).Name
        if ($n -in 'SearchHost', 'StartMenuExperienceHost', 'ShellExperienceHost') { [E]::Escape() } elseif (Other) { $null = [E]::ShowWindow([E]::GetForegroundWindow(), 6) }
        Start-Sleep 1
    }
}
# a folder that another program opens while the menu is open: one tab in this window. Up to v0.8.54 it came twice, as a window too
function Second-Start {
    Close-All; Set-Content "$own\full-menu" 1; $b = 'C:\dua'; New-Item -ItemType Directory $b -Force | Out-Null
    Start-Process $exe $a; $null = Until 25 { [E]::Windows('RustExplorer').Count -gt 0 }; Start-Sleep 3
    $h = [E]::Windows('RustExplorer')[0]; $null = [E]::ShowWindow($h, 3); Start-Sleep 1
    foreach ($try in 1..3) { [E]::Click(330, 125, $true); $menu = Until 10 { [E]::Windows('#32768').Count -gt 0 }; if ($menu) { break } }
    Start-Process $exe $b; Start-Sleep 6; $open = [E]::Windows('#32768').Count -gt 0; $many = [E]::Windows('RustExplorer').Count
    if ($open) { [E]::Click(290, 420, $false) }
    $there = Until 10 { [E]::Title($h) -eq $b }; Start-Sleep 1; $then = @([E]::Windows('RustExplorer') | ForEach-Object { [E]::Title($_) })
    [E]::Escape(); Remove-Item "$own\full-menu"; Close-All
    @{ open = $open; many = $many; ok = $menu -and $open -and $many -eq 1 -and $there -and $then.Count -eq 1; text = "menu $menu, still open after 6 s $open, windows then $many, the folder came $there, at the end: $($then -join ', ')" }
}
# the person goes on in another program while the menu is being made: it must not stay there, where no key and no click elsewhere ends it,
# and the window must go on. Up to v0.8.55 it did stay
function Left-Behind {
    Close-All; Set-Content "$own\full-menu" 1; $seen = @(); $stuck = 0; $came = 0; $tried = 0
    Start-Process $exe $a; $null = Until 25 { [E]::Windows('RustExplorer').Count -gt 0 }; Start-Sleep 3
    $h = [E]::Windows('RustExplorer')[0]; $null = [E]::ShowWindow($h, 9); $null = [E]::SetWindowPos($h, -1, 20, 20, 660, 600, 0); Start-Sleep 1
    foreach ($wait in 0, 0, 0, 20, 40, 0, 0, 0, 0, 10, 0, 0, 0, 0) { # some more than are needed: a terminal or Start may come in between
        if ($tried -eq 6) { break }
        [E]::Click(330, 450, $false); Start-Sleep 1; $list = [E]::Under(330, 145); [E]::Twice(330, 145, 820, 600, $wait); $menu = Until 3 { [E]::Windows('#32768').Count -gt 0 }; Start-Sleep 2
        $front = Other; [E]::Escape(); Start-Sleep 1 # mostly the window above; "Get Started" or a terminal will do as well
        $stays = [E]::Windows('#32768').Count -gt 0; if ($menu) { $came++ }; if ($stays) { $stuck++ }
        if ($list -ne 'SysListView32' -or -not $front) { $seen += "not counted: $list, in front '$front'"; [E]::Escape(); Start-Sleep 1; if (-not $stays) { continue } }
        $tried++; $seen += "after $wait ms: menu seen $menu, in front $front, stays $stays"
        if ($stays) { [E]::Click(330, 450, $false); $null = Until 5 { [E]::Windows('#32768').Count -eq 0 } } # a click into the window itself ends it
        Start-Sleep 1
    }
    $null = [E]::PostMessage($h, 0x10, 0, 0); $closes = Until 6 { [E]::Windows('RustExplorer').Count -eq 0 }
    Remove-Item "$own\full-menu"; Close-All
    @{ stuck = $stuck; tried = $tried; closes = $closes; text = "stays in $stuck of $tried, seen in $came, the window closes then $closes; $($seen -join '; ')" }
}
# a new Windows 11 asks for an account, over everything
if ([E]::Title([E]::GetForegroundWindow()) -eq 'Microsoft account') { Stop-Process -Id ([E]::Owner([E]::GetForegroundWindow())) -Force -ErrorAction SilentlyContinue; Start-Sleep 3 }

$old = Join-Path $tmp 'before.exe'
Invoke-WebRequest "$releases/download/v0.8.46/Winy.exe" -OutFile $old -UseBasicParsing
if ((Winy $old 'install', 'rust-explorer-app', '--yes') -ne 0) { throw $said }
$was = Read-Menu; if (-not $was.menu) { $was = Read-Menu }
Write-Host "::notice title=a menu that stays open, v0.8.46::$($was.text)"
if ($was.menu -or $env:PROCESSOR_ARCHITECTURE -eq 'AMD64') {
    Check $was.menu "the long menu of v0.8.46 opens: $($was.text)"
    Check ($was.hung -gt 0) "v0.8.46 is taken for hung: the test sees the fault; $($was.text)"
} else { Write-Host '::warning title=nothing to compare with::the long menu of v0.8.46 did not open here, seen on ARM64 only, cause unknown' }
if ($Built) { Copy-Item $Built $exe -Force } elseif ((Winy $new 'update', 'rust-explorer-app', '--yes') -ne 0) { throw $said }
$is = Read-Alone; Write-Host "::notice title=a menu that stays open, now::$($is.text)"
Check $is.menu "the long menu opens and stays: $($is.text)"
Check ($is.hung -eq 0 -and $is.ghosts -eq 0) "the window is never taken for hung: $($is.text)"
Check ($is.worst -lt 25) "the tabs stay to be seen: $($is.text)"
Check ($is.ended -and $is.after -lt 25 -and -not $is.still) "a click beside the menu ends it: $($is.text)"
# another program that comes to the front closes the menu: then there was nothing to see. Two windows are a fault, not a reason to look again
foreach ($try in 1..3) { $two = Second-Start; if ($two.open -or $two.many -ne 1) { break } }; Check $two.ok "a folder from another program comes once: $($two.text)"; Write-Host "::notice title=a folder while the menu is open::$($two.text)"
[E]::Window(); Start-Sleep 2
$left = Left-Behind; Write-Host "::notice title=another program while the menu is made::$($left.text)"
Check ($left.stuck -eq 0 -and $left.closes) "the menu does not stay behind: $($left.text)"
Check ($left.tried -ge 4) "it was tried often enough: $($left.text)"
Finish 'a menu that stays open'
