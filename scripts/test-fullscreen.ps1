# F11 in Winy Explorer, on a throwaway machine with a real desktop: the bar leaves the whole screen to it, also at the top edge where
# its tabs are, stays away while the window asks something, and is back after another F11 or when another program comes to the front.
# Until 0.8.52 the bar lay over the tabs. The same is tried in the last release, and noted.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=full screen::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 8)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type -ReferencedAssemblies System, System.Drawing @'
using System; using System.Collections.Generic; using System.Drawing; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class F {
  delegate bool Each(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool r);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  // to be seen: neither hidden nor cloaked
  public static bool Seen(IntPtr h) { int c; return IsWindowVisible(h) && (DwmGetWindowAttribute(h, 14, out c, 4) != 0 || c == 0); }
  public static int Owner(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return (int)p; }
  public static string Class(IntPtr h) { var s = new StringBuilder(80); GetClassName(h, s, 80); return s.ToString(); }
  public static string Title(IntPtr h) { var s = new StringBuilder(400); GetWindowText(h, s, 400); return s.ToString(); }
  public static string Place(IntPtr h) { R r; GetWindowRect(h, out r); return r.l + "," + r.t + "," + r.r + "," + r.b; }
  public static IntPtr[] Windows(string cls) { var v = new List<IntPtr>(); EnumWindows((h, l) => { if (Class(h) == cls && IsWindowVisible(h)) v.Add(h); return true; }, IntPtr.Zero); return v.ToArray(); }
  // the window to be seen at a point of the screen
  public static IntPtr At(int x, int y) { return GetAncestor(WindowFromPoint(new Point(x, y)), 2); }
  public static void Move(int x, int y) { SetCursorPos(x, y); mouse_event(1, 1, 0, 0, IntPtr.Zero); Thread.Sleep(200); }
  // never into another window
  public static bool Click(IntPtr h, int x, int y) { Move(x, y); if (At(x, y) != h) return false; mouse_event(2, 0, 0, 0, IntPtr.Zero); Thread.Sleep(60); mouse_event(4, 0, 0, 0, IntPtr.Zero); Thread.Sleep(200); return true; }
  public static void Key(byte with, byte k) { if (with != 0) keybd_event(with, 0, 0, IntPtr.Zero); keybd_event(k, 0, 0, IntPtr.Zero); Thread.Sleep(60); keybd_event(k, 0, 2, IntPtr.Zero); if (with != 0) keybd_event(with, 0, 2, IntPtr.Zero); Thread.Sleep(200); }
}
'@
$null = [F]::SetProcessDPIAware()
Add-Type -AssemblyName System.Windows.Forms
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $wide, $high = $screen.Width, $screen.Height
$exe = "$pf\winy-files\winy-files.exe"; $own = "$env:APPDATA\rust-explorer"; $shared = "$env:ProgramData\Winy"
$a, $b = 'C:\satu', 'C:\dua'
New-Item -ItemType Directory $a, $b, "$b\isi", $own, $shared -Force | Out-Null
function Until($seconds, $what) { $t = [Diagnostics.Stopwatch]::StartNew(); while (-not (& $what) -and $t.Elapsed.TotalSeconds -lt $seconds) { Start-Sleep -Milliseconds 200 }; [bool](& $what) }
# a key, only while that window is in front: Windows 11 opens its search by itself, and the terminal of the machine takes F11 too
function Front($h) { if ([F]::GetForegroundWindow() -ne $h) { [F]::Move(600, 450); $null = [F]::SetForegroundWindow($h); $null = Until 3 { [F]::GetForegroundWindow() -eq $h } }; [F]::GetForegroundWindow() -eq $h }
function Press($h, $with, $key) { if (Front $h) { [F]::Key($with, $key); '' } else { $f = [F]::GetForegroundWindow(); " (no key: '$([F]::Title($f))' $([F]::Class($f)) is in front)" } }
function Close-All { foreach ($h in [F]::Windows('RustExplorer')) { $null = [F]::PostMessage($h, 0x10, 0, 0) }; $null = Until 10 { [F]::Windows('RustExplorer').Count -eq 0 }; Start-Sleep 1; Remove-Item "$own\tabs-to-open" -ErrorAction SilentlyContinue }
# what is to be seen along that edge of the screen: near its ends and in the middle
function Edge($side) { $y = if ($side -eq 'top') { 4 } else { $high - 5 }; @(0.1, 0.5, 0.9 | ForEach-Object { [F]::At([int]($wide * $_), $y) }) }
function Names($side) { (Edge $side | ForEach-Object { [F]::Class($_) }) -join ', ' }
function Whole($h, $side) { @(Edge $side | Where-Object { $_ -ne $h }).Count -eq 0 }
function Bar($side) { @(Edge $side | Where-Object { [F]::Class($_) -eq 'topbar' }).Count -gt 0 }
# the window in front now. other: one of another program that can be seen, and for that the bar is right to come. Not for a hidden one or one of Winy
function Who {
    $f = [F]::GetForegroundWindow(); $n = (Get-Process -Id ([F]::Owner($f)) -ErrorAction SilentlyContinue).Name; $see = [F]::Seen($f)
    @{ name = $n; text = "'$([F]::Title($f))' $([F]::Class($f)) of $n, to be seen: $see"; other = [bool]($see -and $n -and $n -notmatch '^(winy|topbar|reshell|oxid-settings|plugin-launcher)') }
}
# the search of Windows 11 gives the front to nobody who asks for it: it goes with Escape
function Away {
    $now = Who; if (-not $now.other) { return }
    if ($now.name -in 'SearchHost', 'StartMenuExperienceHost', 'ShellExperienceHost') { [F]::Key(0, 0x1B) } else { $null = [F]::ShowWindow([F]::GetForegroundWindow(), 6) }
    Start-Sleep 1
}

# F11 with the bar at that edge: whether each step is right, and what was seen
function Try-Edge($side) {
    # $over: this step is wrong also when another program comes over the window, and then the bar is right to come
    function Is($ok, $text, $over) { $now = if ($ok) { @{ text = ''; other = $false } } else { Who }; @{ ok = [bool]$ok; text = "$side, $text" + $(if (-not $ok) { " [in front: $($now.text)]" }); again = [bool]($over -and $now.other) } }
    Close-All; Set-Content "$shared\side.txt" $side -NoNewline -Encoding ascii
    Is (Until 15 { Bar $side }) "the bar is there: $(Names $side)"
    foreach ($max in $false, $true) {
        $as = if ($max) { 'from maximized' } else { 'from a window' }
        Set-Content "$own\tabs-to-open" " $a", "*$b" -Encoding ascii
        Start-Process $exe $b; $null = Until 25 { @([F]::Windows('RustExplorer') | Where-Object { [F]::Title($_) -eq $b }).Count }
        $h = [F]::Windows('RustExplorer')[0]; $null = [F]::ShowWindow($h, 9); $null = [F]::MoveWindow($h, 100, 100, 800, 500, $true); Start-Sleep 1
        $null = [F]::Click($h, 600, 450); if ($max) { $null = [F]::ShowWindow($h, 3) }; Start-Sleep 2; $was = [F]::Place($h)
        $no = Press $h 0 0x7A; $ok = Until 5 { Whole $h $side }
        Is ($ok -and [F]::Place($h) -eq "0,0,$wide,$high") "F11 ${as}: $(Names $side) at the edge, the window at $([F]::Place($h))$no" $true
        $hit = [F]::Click($h, 100, 22); $null = Until 4 { [F]::Title($h) -eq $a }; Start-Sleep 2
        Is ($hit -and [F]::Title($h) -eq $a -and (Whole $h $side)) "a click on the other tab: '$([F]::Title($h))', $(Names $side) at the edge" $true
        if (-not $max) {
            $null = [F]::Click($h, 260, 22); $null = Until 4 { [F]::Title($h) -eq $b }; $null = [F]::Click($h, 600, 450); $no = (Press $h 0x11 0x41) + (Press $h 0x10 0x2E)
            $asked = Until 5 { [F]::Class([F]::GetForegroundWindow()) -eq '#32770' }; $box = [F]::GetForegroundWindow(); Start-Sleep 4; $seen = Names $side; $still = Whole $h $side
            Is ($asked -and $still) "while it asks whether to delete ($asked, '$([F]::Title($box))' $([F]::Class($box))): $seen at the edge$no" $true
            $p = Start-Process "$env:windir\System32\charmap.exe" -PassThru; $null = Until 10 { $p.Refresh(); $p.MainWindowHandle -ne 0 -and [F]::GetForegroundWindow() -eq $p.MainWindowHandle }
            $null = Front $p.MainWindowHandle
            Is (Until 8 { Bar $side }) "another program in front ($([F]::Title([F]::GetForegroundWindow()))): $(Names $side) at the edge"
            Stop-Process $p -Force; Start-Sleep 1; if ($asked) { $null = Front $box }; $ok = Until 5 { Whole $h $side }
            Is ($asked -and $ok) "back at the question ($([F]::Class([F]::GetForegroundWindow()))): $(Names $side) at the edge" $true
            if ($asked) { $null = Press $box 0 0x0D } # No
            $null = Until 5 { [F]::GetForegroundWindow() -eq $h }; Start-Sleep 2; $now = Who; if ($now.other) { Away; $null = Front $h }; $null = [F]::Click($h, 600, 450)
            Is (Until 5 { Whole $h $side }) "back in the window: $(Names $side) at the edge$(if ($now.other) { "; before that $($now.text) was in front" })" $true
        }
        $no = Press $h 0 0x7A; $ok = Until 5 { Bar $side }; Start-Sleep 2
        Is ($ok -and (Bar $side) -and [F]::Place($h) -eq $was) "F11 again: $(Names $side) at the edge, the window at $([F]::Place($h)), before $was$no" ([bool]$no)
        Close-All
    }
}
function Try-All { foreach ($side in 'bottom', 'top') { Try-Edge $side } }

# a new Windows 11 asks for an account, over everything
if ([F]::Title([F]::GetForegroundWindow()) -eq 'Microsoft account') { Stop-Process -Id ([F]::Owner([F]::GetForegroundWindow())) -Force -ErrorAction SilentlyContinue; Start-Sleep 3 }

$last = Latest-Release; $old = Join-Path $tmp 'before.exe'
Invoke-WebRequest "$releases/download/$last/Winy.exe" -OutFile $old -UseBasicParsing
foreach ($what in 'topbar', 'rust-explorer-app') { if ((Winy $old 'install', $what, '--yes') -ne 0) { throw $said } }
Start-Sleep 8
Write-Host "::notice title=full screen in ${last}::$(@(Try-All | ForEach-Object { "$(if ($_.ok) { 'right' } else { 'WRONG' }): $($_.text)" }) -join '%0A')"

foreach ($what in 'topbar', 'rust-explorer-app') { if ((Winy $new 'update', $what, '--yes') -ne 0) { throw $said } } # install leaves alone what is there
foreach ($f in @("$pf\topbar\topbar.exe", 'topbar.exe'), @($exe, 'winy-explorer.exe')) {
    if ((Get-FileHash $f[0]).Hash -ne (Get-FileHash "$root\payload\$($f[1])").Hash) { throw "$($f[0]) is not the one of this build" }
}
Start-Sleep 8
Check ([bool](Get-Process topbar -ErrorAction SilentlyContinue)) 'the new bar runs'
$seen = @()
foreach ($side in 'bottom', 'top') {
    foreach ($try in 1..3) {
        $round = @(Try-Edge $side); $wrong = @($round | Where-Object { -not $_.ok })
        if (-not $wrong.Count -or $try -eq 3 -or -not $wrong[0].again) { break }
        # these machines open a terminal or the search of Windows by themselves: all of this side once more, without that window
        Write-Host "::warning title=full screen, once more::$($wrong[0].text)"; Away
    }
    $seen += $round
}
foreach ($r in $seen) { Check $r.ok $r.text }
Check ($seen.Count -eq 22) "all of it was tried: $($seen.Count)"
Write-Host "::notice title=full screen now::$($seen.text -join '%0A')"
Finish 'full screen'
