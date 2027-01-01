# What started by itself and is gone, on a throwaway machine: a task that is removed can be asked for on the page, and the bar says
# once that it is back; the same for a Run key. The bar also keeps the list of the tasks that only an administrator may read.
# The program here is only where.exe, and it is never started.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=tasks::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 8)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class M {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  public static int Owner(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return (int)p; }
  public static string Title(IntPtr h) { var s = new StringBuilder(400); GetWindowText(h, s, 400); return s.ToString(); }
  public static void Wheel(int x, int y, int notches) { SetCursorPos(x, y); for (int i = 0; i < Math.Abs(notches); i++) { mouse_event(0x800, 0, 0, unchecked((uint)(120 * Math.Sign(notches))), IntPtr.Zero); Thread.Sleep(15); } }
  public static void Click(int x, int y) { SetCursorPos(x, y); mouse_event(1, 1, 0, 0, IntPtr.Zero); Thread.Sleep(120); mouse_event(2, 0, 0, 0, IntPtr.Zero); Thread.Sleep(40); mouse_event(4, 0, 0, 0, IntPtr.Zero); }
}
'@
Add-Type -AssemblyName System.Windows.Forms
$null = [M]::SetProcessDPIAware()
function Until($seconds, $what) { $t = [Diagnostics.Stopwatch]::StartNew(); while (-not (& $what) -and $t.Elapsed.TotalSeconds -lt $seconds) { Start-Sleep -Milliseconds 250 }; [bool](& $what) }
# a new Windows 11 asks for an account or for privacy settings at any time, in a window over everything
function Clear-Front { foreach ($i in 1..3) { if ([M]::Title([M]::GetForegroundWindow()) -ne 'Microsoft account') { return }; Stop-Process -Id ([M]::Owner([M]::GetForegroundWindow())) -Force -ErrorAction SilentlyContinue; Start-Sleep 1 } }
function Lines($name) { @(Get-Content "$env:APPDATA\Winy\$name" -Encoding UTF8 -ErrorAction SilentlyContinue) }
function Told($name) { @(Lines 'notices.txt' | ForEach-Object { , ($_ -split "`t") } | Where-Object { $_[3] -eq $name }) }
function Back($name) { @(Told $name | Where-Object { $_[6] -match ' back$' }).Count }
function Gone($name) { @(Lines 'autoruns-gone.txt' | Where-Object { $_ -like "*|$name|*" }) }

$file, $task, $key = "$env:APPDATA\winy-test\late.exe", '\winy-test\late', 'winy-test-run'
New-Item -ItemType Directory "$env:APPDATA\winy-test" -Force | Out-Null; Copy-Item "$env:windir\System32\where.exe" $file
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'; if (-not (Test-Path $run)) { New-Item $run -Force | Out-Null }
function Put-Key { Set-ItemProperty $run $key $file }
function Put-Task { $null = Register-ScheduledTask -TaskPath '\winy-test\' -TaskName 'late' -Action (New-ScheduledTaskAction -Execute $file) -Trigger (New-ScheduledTaskTrigger -Once -At '2035-01-01') -Force }
function Take-Task { Unregister-ScheduledTask -TaskPath '\winy-test\' -TaskName 'late' -Confirm:$false }
Put-Key
$null = Register-ScheduledTask -TaskPath '\winy-test\' -TaskName 'closed' -User 'SYSTEM' -Force -Action (New-ScheduledTaskAction -Execute 'cmd.exe' -Argument '/c rem -p secret') -Trigger (New-ScheduledTaskTrigger -Once -At '2035-01-01')

Write-Host '== the first look'
foreach ($what in 'topbar', 'rust-settings') { if ((Winy $new 'install', $what, '--yes') -ne 0) { throw $said } }
Check (Until 150 { (Lines 'autoruns-admin.txt').Count -gt 0 }) 'the bar keeps the list of the tasks for Settings'
$all = Lines 'autoruns-admin.txt'; $closed = @($all | Where-Object { $_ -like '\winy-test\closed*' })
Check ($closed.Count -eq 1 -and $closed[0] -match "`tTimed admin`t`"cmd\.exe`"`tC:\\Windows\\System32\\cmd\.exe`ttool$") "the program, its file and that it is a tool: $closed"
Check ("$all" -notmatch 'secret' -and $all.Count -gt 20) "$($all.Count) tasks, and no arguments"
Start-Sleep 20
Check ((Gone '*').Count -eq 0 -and (Told $key).Count -eq 0) "nothing is gone, and what was there is not told ($((Lines 'autoruns-gone.txt').Count))"

Write-Host '== a task comes and goes'
Put-Task; Check (Until 90 { (Told $task).Count -eq 1 }) "a new task is told ($((Told $task).Count))"
Take-Task; Check (Until 90 { (Gone $task).Count -eq 1 }) "and is missed when it is removed ($(Lines 'autoruns-gone.txt'))"
# the page with that notice alone has 14 lines of 52 pixels: copy, save, the day, the program, what and how, who, the file, show it,
# not seen, "Tell me if this comes back" (the 10th), copy, a gap, "Clear the list" and a remark
[IO.File]::WriteAllText("$env:APPDATA\Winy\notices.txt", (((Told $task)[0] -join "`t") + "`n"))
function Wanted { (Lines 'autoruns-wanted.txt').Count }
Clear-Front
$p = Start-Process "$pf\winy-settings\winy-settings.exe" 'winy-notices' -PassThru
$null = Until 20 { $p.Refresh(); $p.MainWindowHandle -ne 0 }; $w = $p.MainWindowHandle; $null = [M]::SetForegroundWindow($w); Start-Sleep 3
$r = New-Object M+R; $null = [M]::GetWindowRect($w, [ref]$r); $x = [int]($r.l + ($r.r - $r.l) * 0.6)
function Clip { try { [Windows.Forms.Clipboard]::GetText() } catch { '' } }
[Windows.Forms.Clipboard]::Clear(); $y = $r.t + 60; $copied = ''
while (-not $copied -and $y -lt $r.b - 40) { [M]::Click($x, $y); Start-Sleep -Milliseconds 350; $copied = Clip; if (-not $copied) { $y += 14 } }
$y += 10; if ($y + [int](13.5 * 52) + 24 -gt $r.b) { [M]::Wheel($x, [int](($r.t + $r.b) / 2), -40); Start-Sleep 2; $y = $r.b - 24 - [int](4.5 * 52) } else { $y += 9 * 52 }
[M]::Click($x, $y); Check (Until 5 { (Wanted) -eq 1 }) "one click on the page asks for it, at $($y - $r.t) of $($r.b - $r.t) ($(Lines 'autoruns-wanted.txt'))"
Start-Sleep 1; [M]::Click($x, $y); Check (Until 5 { (Wanted) -eq 0 }) "a second one does not any more ($(Wanted))"
Start-Sleep 1; [M]::Click($x, $y); Check (Until 5 { (Wanted) -eq 1 }) "and a third one does ($(Wanted))"
Stop-Process -Id $p.Id -Force

Write-Host '== it comes back'
Put-Task; Check (Until 90 { (Back $task) -eq 1 }) "the task is back, and that is told ($((Told $task | ForEach-Object { $_[6] }) -join ', '))"
Check ((Wanted) -eq 0 -and (Gone $task).Count -eq 0) "nothing more is asked for, and it is not missed ($(Wanted), $((Gone $task).Count))"
# the Run key was there before Winy: it has no notice, only its line in "Not seen any more"
Take-Task; Remove-ItemProperty $run $key
Check (Until 90 { (Gone $task).Count -eq 1 -and (Gone $key).Count -eq 1 }) "both are gone ($((Lines 'autoruns-gone.txt') -join ', '))"
[IO.File]::WriteAllText("$env:APPDATA\Winy\autoruns-wanted.txt", "$((Gone $key)[0])`n")
Put-Task; Put-Key
Check (Until 90 { (Back $key) -eq 1 }) "the Run key is back, and that is told ($((Told $key | ForEach-Object { $_[6] }) -join ', '))"
Start-Sleep 40
Check ((Told $task).Count -eq 2 -and (Back $task) -eq 1) "the task is told once, as nobody asked again ($((Told $task).Count))"

Write-Host '== the bar starts again'
$before = (Lines 'notices.txt').Count
Stop-Process -Name topbar -Force; Start-Sleep 2; Start-ScheduledTask 'topbar'; Start-Sleep 80
Check ([bool](Get-Process topbar -ErrorAction SilentlyContinue) -and (Lines 'notices.txt').Count -eq $before -and (Gone $task).Count -eq 0) "nothing is told a second time ($before, then $((Lines 'notices.txt').Count))"
Finish 'tasks'
