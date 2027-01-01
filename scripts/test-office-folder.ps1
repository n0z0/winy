# How people find lending the PC, on a throwaway machine with a real desktop: the question that is asked once after an update, the
# menu of a folder in Winy Explorer, and a Settings window from before an update that must not hide the new pages. The notice that
# updates do not get through uses the same window.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=office folder::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Seen)%0A$(Install-Log 8)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type -ReferencedAssemblies System, System.Drawing @'
using System; using System.Collections.Generic; using System.Drawing; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class U {
  delegate bool Each(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetMenuString(IntPtr m, uint i, StringBuilder s, int n, uint f);
  [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr m);
  [DllImport("user32.dll")] static extern uint GetMenuItemID(IntPtr m, int i);
  [DllImport("user32.dll")] static extern bool GetMenuItemRect(IntPtr h, IntPtr m, uint i, out R r);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool r);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  public static int Owner(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return (int)p; }
  public static IntPtr[] Windows(string cls) { var v = new List<IntPtr>(); EnumWindows((h, l) => { var s = new StringBuilder(80); GetClassName(h, s, 80); if (s.ToString() == cls && IsWindowVisible(h)) v.Add(h); return true; }, IntPtr.Zero); return v.ToArray(); }
  public static string Title(IntPtr h) { var s = new StringBuilder(400); GetWindowText(h, s, 400); return s.ToString(); }
  public static R Rect(IntPtr h) { R r; GetWindowRect(h, out r); return r; }
  // somebody is at the PC
  public static void Nudge() { mouse_event(1, 3, 3, 0, IntPtr.Zero); mouse_event(1, -3, -3, 0, IntPtr.Zero); }
  public static void Click(int x, int y, bool right) { SetCursorPos(x, y); Thread.Sleep(250); mouse_event(right ? 8u : 2u, 0, 0, 0, IntPtr.Zero); Thread.Sleep(80); mouse_event(right ? 16u : 4u, 0, 0, 0, IntPtr.Zero); }
  public static void Key(byte k) { keybd_event(k, 1, 0, IntPtr.Zero); Thread.Sleep(60); keybd_event(k, 1, 2, IntPtr.Zero); }
  // the middle of the line with this number in the open menu, empty when it has none
  public static int[] Line(uint id) { foreach (var h in Windows("#32768")) { var m = SendMessage(h, 0x1E1, IntPtr.Zero, IntPtr.Zero); int n = GetMenuItemCount(m);
    for (int i = 0; i < n; i++) if (GetMenuItemID(m, i) == id) { R r; if (GetMenuItemRect(IntPtr.Zero, m, (uint)i, out r)) return new[] { (r.l + r.r) / 2, (r.t + r.b) / 2 }; } } return new int[0]; }
}
'@
$null = [U]::SetProcessDPIAware()
$state = 'HKLM:\SOFTWARE\Winy\lend'; $exe = "$pf\winy-files\winy-files.exe"; $settings = "$pf\winy-settings\winy-settings.exe"
function Until($seconds, $what) { $t = [Diagnostics.Stopwatch]::StartNew(); while (-not (& $what) -and $t.Elapsed.TotalSeconds -lt $seconds) { Start-Sleep -Milliseconds 200 }; [bool](& $what) }
function State($name) { (Get-ItemProperty $state -ErrorAction SilentlyContinue).$name }
function Seen { "Settings: $(@([U]::Windows('WinySettings')).Count), folders: $(@([U]::Windows('RustExplorer') | ForEach-Object { [U]::Title($_) }) -join ', '), question: $(@([U]::Windows('WinyOfficeQuestion')).Count), in front: $([U]::Title([U]::GetForegroundWindow())), office folders: $(State folders)" }
function Programs { 'at ' + (Get-Date -Format 'HH:mm:ss') + ': ' + (@(Get-Process winy*, runas -ErrorAction SilentlyContinue | ForEach-Object { $_.Name + ' since ' + $_.StartTime }) -join ', ') }
function Close-All($cls) { foreach ($h in [U]::Windows($cls)) { $null = [U]::PostMessage($h, 0x10, 0, 0) }; $null = Until 10 { @([U]::Windows($cls)).Count -eq 0 } }
# what the hourly task does, as SYSTEM and without waiting for the answer
function Watch-Now {
    $act = New-ScheduledTaskAction -Execute "$pf\Winy\Winy.exe" -Argument 'autoupdate watch'
    Register-ScheduledTask -TaskName 'test-watch' -Action $act -User 'SYSTEM' -RunLevel Highest -Force | Out-Null
    [U]::Nudge(); Start-ScheduledTask 'test-watch'
}
function Watch-Over { Until 60 { (Get-ScheduledTask 'test-watch').State -ne 'Running' } }
if ([U]::Title([U]::GetForegroundWindow()) -eq 'Microsoft account') { Stop-Process -Id ([U]::Owner([U]::GetForegroundWindow())) -Force; Start-Sleep 3 }

if ((Winy $new 'install', 'rust-settings', 'rust-explorer-app', '--yes') -ne 0) { throw $said }
if ((Winy "$pf\Winy\Winy.exe" 'autoupdate', 'off') -ne 0) { Write-Host "    $said" } # the check asks its question also then
Close-All 'WinySettings'

Write-Host '== the question'
Watch-Now
$there = Until 60 { [U]::Nudge(); @([U]::Windows('WinyOfficeQuestion')).Count -eq 1 }
Check $there "it is asked on the desktop: $(Seen)"
if ($there) {
    Start-Sleep 1; $r = [U]::Rect([U]::Windows('WinyOfficeQuestion')[0])
    [U]::Click($r.r - [int](($r.r - $r.l) * 0.2), $r.b - 25, $false) # Choose folder
    Check (Until 25 { @([U]::Windows('WinySettings')).Count -eq 1 }) "a click opens Settings: $(Seen)"
}
Check ((Watch-Over) -and (State offered) -eq '1') "it is kept that it was asked: $(State offered)"
Check (-not (State folders)) 'nothing was changed by it'
Close-All 'WinySettings'
Watch-Now; $null = Watch-Over; Start-Sleep 2
Check (@([U]::Windows('WinyOfficeQuestion')).Count -eq 0) "it is asked once: $(Seen)"

Write-Host '== the menu of a folder'
$where = 'C:\ujian'; $folder = "$where\Dokumen Kantor"; New-Item -ItemType Directory $folder -Force | Out-Null; Set-Content "$folder\a.txt" 'text'
function Menu {
    Close-All 'RustExplorer'; Close-All 'WinySettings'
    Start-Process $exe "/select,`"$folder`""; $null = Until 25 { @([U]::Windows('RustExplorer')).Count -gt 0 }; Start-Sleep 3
    $h = [U]::Windows('RustExplorer')[0]; $null = [U]::ShowWindow($h, 9); $null = [U]::MoveWindow($h, 40, 20, 900, 700, $true)
    $null = [U]::SetWindowPos($h, -1, 0, 0, 0, 0, 3); Start-Sleep 1
    $r = [U]::Rect($h); [U]::Click($r.l + 330, $r.t + 125, $true)
    $null = Until 15 { @([U]::Windows('#32768')).Count -gt 0 }; Start-Sleep 1
    , [U]::Line(0x9022)
}
$at = Menu
Check ($at.Count -eq 2) "the menu offers it: $(Seen)"
if ($at.Count -eq 2) {
    [U]::Click($at[0], $at[1], $false)
    Check (Until 60 { (State folders) -eq $folder }) "the folder is an office folder: $(State folders); $(State failure)"
    # the folders are written in the middle of the work. After that Windows makes the profile of the account out of C:\Users\Default, which
    # holds a whole Rust toolchain on these machines. `failure` is written last (empty: all went well), and only when that program has
    # ended does Winy Explorer open Settings
    $t = [Diagnostics.Stopwatch]::StartNew()
    $done = Until 240 { $null -ne (State failure) }; $took = [int]$t.Elapsed.TotalSeconds
    Check ($done -and -not (State failure)) "the work for it ended well, $took s after the folder was named: $(State failure); profile: $(Test-Path C:\Users\Pinjam); $(Programs)"
    Check (Until 25 { @([U]::Windows('WinySettings')).Count -eq 1 }) "Settings shows it, after $took s of work: $(Seen); $(Programs); $(Get-Content "$env:LOCALAPPDATA\Winy\rust-settings-crash.log" -TotalCount 1 -ErrorAction SilentlyContinue)"
    Check ([bool](Get-LocalUser Pinjam -ErrorAction SilentlyContinue)) 'the account is there'
    $at = Menu
    Check ($at.Count -eq 2) 'the menu offers to take it back'
    if ($at.Count -eq 2) { [U]::Click($at[0], $at[1], $false) }
    Check (Until 60 { -not (State folders) }) "it is an ordinary folder again: $(State folders)"
    Check (-not (Get-LocalUser Pinjam).Enabled) 'nobody can sign in to the account'
    Check (Until 25 { @([U]::Windows('WinySettings')).Count -eq 1 }) "Settings shows that too: $(Seen)" # and must not come up later, among the next checks
    # somebody closes the window of the folder while it is still being worked on. Up to v0.8.54 Settings never came then
    $early = $false; $what = 'not tried'
    foreach ($try in 1..3) {
        $at = Menu; if ($at.Count -ne 2) { continue }
        $at_work = { @(Get-Process Winy -ErrorAction SilentlyContinue | Where-Object { $_.StartTime -gt $since }).Count -gt 0 }; $since = Get-Date
        [U]::Click($at[0], $at[1], $false); $began = Until 10 $at_work
        foreach ($h in [U]::Windows('RustExplorer')) { $null = [U]::PostMessage($h, 0x10, 0, 0) }
        $null = Until 3 { @([U]::Windows('RustExplorer')).Count -eq 0 }; $closed = @([U]::Windows('RustExplorer')).Count -eq 0; $early = $closed -and (& $at_work)
        $t = [Diagnostics.Stopwatch]::StartNew(); $null = Until 240 { -not (& $at_work) }
        $what = "try ${try}: at work $began, closed $closed, still at work then $early, ended after $([int]$t.Elapsed.TotalSeconds) s"
        if ($early) { break }
    }
    Check ($early -and (Until 25 { @([U]::Windows('WinySettings')).Count -eq 1 })) "the folder was closed too early, and Settings comes all the same: $what; $(Seen); $(Programs)"
    Check (Until 10 { @(Get-Process winy-files -ErrorAction SilentlyContinue).Count -eq 0 }) "nothing stays behind of it: $(Programs)"
}
[U]::Key(27); Close-All 'RustExplorer'; Close-All 'WinySettings'

Write-Host '== a Settings window from before an update'
Start-Process $settings; $null = Until 25 { @([U]::Windows('WinySettings')).Count -eq 1 }
Check (@([U]::Windows('WinySettings')).Count -eq 1) "one window to start with: $(Seen)"
$first = [U]::Owner([U]::Windows('WinySettings')[0])
Start-Process $settings; Start-Sleep 4
Check ((@([U]::Windows('WinySettings')).Count -eq 1) -and [U]::Owner([U]::Windows('WinySettings')[0]) -eq $first) "without an update the same window comes back: $(Seen)"
Move-Item $settings "$settings.old1"; Copy-Item "$settings.old1" $settings # as an update does it
Start-Process $settings
Check (Until 25 { $w = @([U]::Windows('WinySettings')); $w.Count -eq 1 -and [U]::Owner($w[0]) -ne $first }) "after one a new window takes its place: $(Seen)"
Close-All 'WinySettings'
Write-Host '== updates that do not get through' # neither from GitHub nor from the copy on the site
$hosts = "$env:SystemRoot\System32\drivers\etc\hosts"; $before = [IO.File]::ReadAllText($hosts); $memory = "$pf\Winy\watch.txt"
[IO.File]::AppendAllText($hosts, "`r`n0.0.0.0 github.com`r`n0.0.0.0 api.github.com`r`n0.0.0.0 n0z0.if.co.id`r`n"); Clear-DnsClientCache
$null = Winy "$pf\Winy\Winy.exe" 'autoupdate', 'on'; Start-Sleep 3
$null = Until 90 { (Get-ScheduledTask 'Winy-update' -ErrorAction SilentlyContinue).State -ne 'Running' }
Close-All 'WinyOfficeQuestion'
Set-Content $memory "ok=1`nfailures=5`noff=0`ntold=0"
Watch-Now; $null = Watch-Over; Start-Sleep 2
Check (@([U]::Windows('WinyOfficeQuestion')).Count -eq 0) "a few hours without updates are nobody's business: $(Seen)"
Set-Content $memory "ok=1`nfailures=23`noff=0`ntold=0"
Watch-Now
$there = Until 90 { [U]::Nudge(); @([U]::Windows('WinyOfficeQuestion')).Count -eq 1 }
Check $there "after a day the person is told: $(Seen); $((Get-Content $memory) -join ' ')"
if ($there) {
    Start-Sleep 1; $r = [U]::Rect([U]::Windows('WinyOfficeQuestion')[0])
    [U]::Click($r.r - [int](($r.r - $r.l) * 0.2), $r.b - 25, $false) # See updates
    Check (Until 25 { @([U]::Windows('WinySettings')).Count -eq 1 }) "a click opens Settings: $(Seen)"
}
$null = Watch-Over
Check ((Get-Content $memory -Raw) -match 'told=1') "it is kept that they were told: $((Get-Content $memory) -join ' ')"
Close-All 'WinySettings'
Watch-Now; $null = Watch-Over; Start-Sleep 2
Check (@([U]::Windows('WinyOfficeQuestion')).Count -eq 0) "and told once: $(Seen)"
[IO.File]::WriteAllText($hosts, $before); Clear-DnsClientCache
Finish 'finding the office folder'
