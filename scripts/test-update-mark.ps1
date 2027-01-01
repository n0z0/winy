# The mark for updates on the bar, on a throwaway machine with a real desktop: it is there when programs run an old version or a new
# release waits, and one real click updates to the last release and starts the programs again, the bar too. Nothing is asked.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=update mark::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 25)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type -ReferencedAssemblies System, System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices;
public static class U {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, IntPtr t);
  public static void Move(int x, int y) { SetCursorPos(x, y); mouse_event(1, 1, 0, 0, IntPtr.Zero); }
  public static void Click() { mouse_event(2, 0, 0, 0, IntPtr.Zero); mouse_event(4, 0, 0, 0, IntPtr.Zero); }
  // the middle of the mark: its green, in the lowest part of the screen
  public static int[] Mark(int w, int h) { using (var b = new Bitmap(w, 60)) { using (var g = Graphics.FromImage(b)) g.CopyFromScreen(0, h - 60, 0, 0, b.Size); long x = 0, y = 0, n = 0;
    for (int i = 0; i < w; i++) for (int j = 0; j < 60; j++) { var c = b.GetPixel(i, j); if (Math.Abs(c.R - 30) < 14 && Math.Abs(c.G - 132) < 14 && Math.Abs(c.B - 73) < 14) { x += i; y += j; n++; } }
    return n < 20 ? new int[] { 0, 0, (int)n } : new int[] { (int)(x / n), h - 60 + (int)(y / n), (int)n }; } }
}
'@
Add-Type -AssemblyName System.Windows.Forms
$null = [U]::SetProcessDPIAware()
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$exe, $tools, $data = "$home_\Winy.exe", "$pf\wintools\wintools.exe", "$env:ProgramData\Winy"
function Mark { [U]::Mark($screen.Width, $screen.Height) }
function Until($seconds, [scriptblock]$what) { $end = (Get-Date).AddSeconds($seconds); do { if (& $what) { return $true }; Start-Sleep -Milliseconds 300 } while ((Get-Date) -lt $end); $false }
function Click-Mark { $m = Mark; [U]::Move($m[0], $m[1]); Start-Sleep -Milliseconds 500; [U]::Click(); [U]::Move(200, 200) }
function Calc { @(Get-CimInstance Win32_Process -Filter "Name='wintools.exe'") }
function Bar { Get-Process topbar -ErrorAction SilentlyContinue | Sort-Object StartTime | Select-Object -Last 1 }
# the updater writes into the folder of its log, a release before that into the one of the settings
function Kept($name) { Get-Item "$env:ProgramData\plugin-launcher\$name", "$data\$name" -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1 }
function Told { $f = Kept 'update-progress.txt'; if ($f) { Get-Content $f.FullName -Raw -ErrorAction SilentlyContinue } }
function Phase { [regex]::Match("$(Told)", '(?m)^phase=(\w+)').Groups[1].Value }

Check ((Winy $new 'install', 'topbar', 'wintools', '--yes') -eq 0) "installed: $said"
Disable-ScheduledTask 'Winy-update' | Out-Null # the hourly check must not come first
Check ((Winy $exe 'autoupdate', 'notify', 'on') -eq 0) 'nothing goes in by itself'
$latest = Latest-Release
[U]::Move(200, 200)

Write-Host '== nothing to do'
Set-Content "$home_\version.txt" 'v99.0.0' -NoNewline # newer than any release
Check ((Winy $exe 'autoupdate', 'all') -eq 0) 'nothing newer is no failure'
Check ((Phase) -ne 'done') "and opens no window ($(Phase))"
Start-Process $tools -ArgumentList 'calc'; Start-Sleep 8
Check ((Mark)[0] -eq 0) "no mark ($((Mark) -join ','))"

Write-Host '== a program runs the old version'
$was = @(Calc | ForEach-Object ProcessId); $bar = (Bar).Id
Check ($was.Count -eq 1) 'the calculator is open'
Move-Item $tools "$tools.old1"; Copy-Item "$tools.old1" $tools; (Get-Item $tools).LastWriteTime = Get-Date
(Kept 'update-state.txt').LastWriteTime = Get-Date # what an update writes at its end
Check (Until 30 { (Mark)[0] -gt 0 }) "the mark comes ($((Mark) -join ','))"
Click-Mark
Check (Until 40 { (Phase) -eq 'done' }) "the click started it ($(Phase))"
$is = @(Calc | ForEach-Object ProcessId)
Check ($is.Count -eq 1 -and $is[0] -ne $was[0]) "the calculator is open again, as the new version ($was, $is)"
Check ((Bar).Id -eq $bar) 'the bar was not old and stayed'
Check (Until 30 { (Mark)[0] -eq 0 }) 'the mark goes'

Write-Host "== $latest waits"
Get-Process Winy -ErrorAction SilentlyContinue | Stop-Process -Force # the window of before
Set-Content "$home_\version.txt" $own -NoNewline; Remove-Item "$env:ProgramData\plugin-launcher\update-progress.txt", "$data\update-progress.txt" -ErrorAction SilentlyContinue
$p = Start-Process $exe -ArgumentList 'autoupdate', 'watch' -PassThru -WindowStyle Hidden; $null = $p.WaitForExit(60000)
Check (Until 30 { (Mark)[0] -gt 0 }) "the mark comes ($((Mark) -join ','))"
Start-Sleep 2; Get-Process Winy -ErrorAction SilentlyContinue | Stop-Process -Force # the popup
$hash = (Get-FileHash "$pf\topbar\topbar.exe").Hash; $was = @(Calc | ForEach-Object ProcessId); $bar = (Bar).Id
Click-Mark
$window = Until 60 { [U]::FindWindow('WinyUpdateStatus', [IntPtr]::Zero) -ne [IntPtr]::Zero }
Check $window 'a window tells how far it is'
Check (Until 240 { (Phase) -in 'done', 'failed' -and (Bar) -and (Bar).Id -ne $bar }) "it ends ($(Phase)), and the bar is another one"
Start-Sleep 5
Check ((Phase) -eq 'done') "without a failure: $(Told)"
Check ((Get-Content "$home_\version.txt" -Raw).Trim() -eq $latest) "installed: $(Get-Content "$home_\version.txt" -Raw)"
Check ((Get-FileHash "$pf\topbar\topbar.exe").Hash -ne $hash) 'the file of the bar is the one of the release'
Check ((Bar) -and (Bar).StartTime -gt (Get-Item "$pf\topbar\topbar.exe").LastWriteTime) 'the bar that runs is the new one'
$is = @(Calc | ForEach-Object ProcessId)
Check ($is.Count -eq 1 -and $is[0] -notin $was) "the calculator is open again ($was, $is)"
Write-Host "::notice title=update mark::$own to $latest with one click. Log:%0A$(Install-Log 12)"
$null = Winy $exe 'rollback', '--yes'
Finish 'update mark'
