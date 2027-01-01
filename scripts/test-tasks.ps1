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
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint f);
  [StructLayout(LayoutKind.Sequential)] public struct P { public int x, y; }
  public static IntPtr At(int x, int y) { P p; p.x = x; p.y = y; return GetAncestor(WindowFromPoint(p), 2); }
  public static void Raise(IntPtr h) { SetWindowPos(h, new IntPtr(-1), 0, 0, 0, 0, 3); SetForegroundWindow(h); }
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte scan, uint f, IntPtr e);
  public static void Escape() { keybd_event(0x1b, 0, 0, IntPtr.Zero); Thread.Sleep(40); keybd_event(0x1b, 0, 2, IntPtr.Zero); }
  public static int Owner(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return (int)p; }
  public static string Title(IntPtr h) { var s = new StringBuilder(400); GetWindowText(h, s, 400); return s.ToString(); }
  public static void Wheel(int x, int y, int notches) { SetCursorPos(x, y); for (int i = 0; i < Math.Abs(notches); i++) { mouse_event(0x800, 0, 0, unchecked((uint)(120 * Math.Sign(notches))), IntPtr.Zero); Thread.Sleep(15); } }
  public static void Click(int x, int y) { SetCursorPos(x, y); mouse_event(1, 1, 0, 0, IntPtr.Zero); Thread.Sleep(120); mouse_event(2, 0, 0, 0, IntPtr.Zero); Thread.Sleep(40); mouse_event(4, 0, 0, 0, IntPtr.Zero); }
}
'@
Add-Type -AssemblyName System.Windows.Forms
$null = [M]::SetProcessDPIAware()
function Until($seconds, $what) { $t = [Diagnostics.Stopwatch]::StartNew(); while (-not (& $what) -and $t.Elapsed.TotalSeconds -lt $seconds) { Start-Sleep -Milliseconds 250 }; [bool](& $what) }
# a new Windows 11 asks for an account or for privacy settings at any time, in a window over everything, and the Start menu comes up
# when that is ended. Winy shows no notice below them, and no click gets to its page
$above = [Collections.Generic.List[string]]::new()
function Away($h) {
    $o = Get-Process -Id ([M]::Owner($h)) -ErrorAction SilentlyContinue; $n = "'$([M]::Title($h))' of $($o.Name)"; if (-not $above.Contains($n)) { $above.Add($n) }
    if ($o.Name -in 'WWAHost', 'UserOOBEBroker', 'SystemSettings') { Stop-Process -Id $o.Id -Force -ErrorAction SilentlyContinue } elseif ($o.Name -in 'StartMenuExperienceHost', 'SearchHost', 'ShellExperienceHost') { [M]::Escape() }
    Start-Sleep 1
}
function Clear-Front { foreach ($i in 1..6) { $h = [M]::GetForegroundWindow(); if ((Get-Process -Id ([M]::Owner($h)) -ErrorAction SilentlyContinue).Name -notin 'WWAHost', 'StartMenuExperienceHost', 'SearchHost') { return }; Away $h } }
function Click($x, $y) { foreach ($i in 1..8) { $h = [M]::At($x, $y); if ($h -eq $w) { break }; Away $h; [M]::Raise($w) }; [M]::Click($x, $y) }
Clear-Front
# without standing in the way when the bar puts a new file in its place
function Lines($name) {
    try { $f = [IO.File]::Open("$env:APPDATA\Winy\$name", 'Open', 'Read', 'ReadWrite, Delete') } catch { return }
    $s = New-Object IO.StreamReader $f; $t = $s.ReadToEnd(); $s.Dispose(); $t -split "`r?`n" | Where-Object { $_ }
}
# one alone comes out of these as it is: always @(Told ...)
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
$null = Winy "$home_\Winy.exe" 'autoupdate', 'off' # else the released Winy comes in the middle of this
Check (Until 150 { @(Lines 'autoruns-admin.txt').Count -gt 0 }) 'the bar keeps the list of the tasks for Settings'
$all = @(Lines 'autoruns-admin.txt'); $closed = @($all | Where-Object { $_ -like '\winy-test\closed*' })
Check ($closed.Count -eq 1 -and $closed[0] -match "`tTimed admin`t`"cmd\.exe`"`tC:\\Windows\\System32\\cmd\.exe`ttool$") "the program, its file and that it is a tool: $closed"
Check ("$all" -notmatch 'secret' -and $all.Count -gt 20) "$($all.Count) tasks, and no arguments"
Start-Sleep 20
Check (@(Gone '*winy-test*').Count -eq 0 -and @(Told $key).Count -eq 0) "nothing is gone, and what was there is not told (of Windows $(@(Lines 'autoruns-gone.txt').Count) are gone)"
function Secrets { @(Get-ChildItem "$env:APPDATA\Winy" -File | Where-Object { "$(Lines $_.Name)" -match 'secret' } | ForEach-Object { $_.Name }) }
Check ((Secrets).Count -eq 0 -and "$(Lines 'autoruns-tasks.txt')" -match 'closed\|"cmd\.exe" sha256:') "what was seen is remembered without arguments ($(Secrets))"

Write-Host '== a task comes and goes'
Put-Task; Check (Until 90 { @(Told $task).Count -eq 1 }) "a new task is told ($(@(Told $task).Count))"
Take-Task; Check (Until 90 { @(Gone $task).Count -eq 1 }) "and is missed when it is removed ($(Lines 'autoruns-gone.txt'))"
# the page with that notice alone has 14 lines of 52 pixels: copy, save, the day, the program, what and how, who, the file, show it,
# not seen, "Tell me if this comes back" (the 10th), copy, a gap, "Clear the list" and a remark
[IO.File]::WriteAllText("$env:APPDATA\Winy\notices.txt", ((@(Told $task)[0] -join "`t") + "`n"))
function Wanted { @(Lines 'autoruns-wanted.txt').Count }
Clear-Front
$p = Start-Process "$pf\winy-settings\winy-settings.exe" 'winy-notices' -PassThru
$null = Until 20 { $p.Refresh(); $p.MainWindowHandle -ne 0 }; $w = $p.MainWindowHandle; [M]::Raise($w); Start-Sleep 3
$r = New-Object M+R; $null = [M]::GetWindowRect($w, [ref]$r); $x = [int]($r.l + ($r.r - $r.l) * 0.6)
function Clip { try { [Windows.Forms.Clipboard]::GetText() } catch { '' } }
[Windows.Forms.Clipboard]::Clear(); $y = $r.t + 60; $copied = ''
while (-not $copied -and $y -lt $r.b - 40) { Click $x $y; Start-Sleep -Milliseconds 350; $copied = Clip; if (-not $copied) { $y += 14 } }
$y += 10; if ($y + [int](13.5 * 52) + 24 -gt $r.b) { [M]::Wheel($x, [int](($r.t + $r.b) / 2), -40); Start-Sleep 2; $y = $r.b - 24 - [int](4.5 * 52) } else { $y += 9 * 52 }
Click $x $y; Check (Until 5 { (Wanted) -eq 1 }) "one click on the page asks for it, at $($y - $r.t) of $($r.b - $r.t) ($(Lines 'autoruns-wanted.txt'); in the way: $($above -join ', '))"
Start-Sleep 1; Click $x $y; Check (Until 5 { (Wanted) -eq 0 }) "a second one does not any more ($(Wanted))"
Start-Sleep 1; Click $x $y; Check (Until 5 { (Wanted) -eq 1 }) "and a third one does ($(Wanted))"
Stop-Process -Id $p.Id -Force

Write-Host '== it comes back'
Put-Task; Check (Until 90 { (Back $task) -eq 1 }) "the task is back, and that is told ($((Told $task | ForEach-Object { $_[6] }) -join ', '))"
Check ((Wanted) -eq 0 -and @(Gone $task).Count -eq 0) "nothing more is asked for, and it is not missed ($(Wanted), $(@(Gone $task).Count))"
# the Run key was there before Winy: it has no notice, only its line in "Not seen any more"
Take-Task; Remove-ItemProperty $run $key
Check (Until 90 { @(Gone $task).Count -eq 1 -and @(Gone $key).Count -eq 1 }) "both are gone ($((Lines 'autoruns-gone.txt') -join ', '))"
[IO.File]::WriteAllText("$env:APPDATA\Winy\autoruns-wanted.txt", "$(@(Gone $key)[0])`n")
Put-Task; Put-Key
Check (Until 90 { (Back $key) -eq 1 }) "the Run key is back, and that is told ($((Told $key | ForEach-Object { $_[6] }) -join ', '))"
Start-Sleep 40
Check (@(Told $task).Count -eq 2 -and (Back $task) -eq 1) "the task is told once, as nobody asked again ($(@(Told $task).Count))"

$others = @(Lines 'autoruns-gone.txt' | Where-Object { $_ -notlike '*winy-test*' })
Check ($others.Count -lt 10) "few of Windows' own are missed ($($others.Count): $($others -join ', '))"
Set-ItemProperty $run $key "`"$file`" /new"
Check ((Until 90 { @(Told $key).Count -eq 2 }) -and @(Gone $key).Count -eq 0) "an entry with another command is told and not missed ($(@(Told $key).Count), $(Gone $key))"

Write-Host '== who may read a task'
$s = New-Object -ComObject Schedule.Service; $s.Connect(); $f = $s.GetFolder('\winy-test')
function Put-Xml($name, $arguments, $who) {
    $xml = '<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task"><Triggers><TimeTrigger><StartBoundary>2035-01-01T00:00:00</StartBoundary></TimeTrigger></Triggers>' +
        "<Principals><Principal id=`"a`"><UserId>S-1-5-18</UserId></Principal></Principals><Actions Context=`"a`"><Exec><Command>$file</Command><Arguments>$arguments</Arguments></Exec></Actions></Task>"
    $null = $f.RegisterTask($name, $xml, 6, $null, $null, 5, $who)
}
Put-Xml 'shut' '-p secret' 'D:P(A;;FA;;;SY)(A;;FA;;;BA)'; Put-Xml 'open' '-p shown' 'D:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FR;;;AU)'
Check (Until 90 { @(Told '\winy-test\shut').Count -eq 1 -and @(Told '\winy-test\open').Count -eq 1 }) 'both are told'
$shut, $open = @(Told '\winy-test\shut')[0], @(Told '\winy-test\open')[0]
Check ($shut[5] -eq "`"$file`" $([char]0x2026)" -and $shut[4] -eq $file) "what only an administrator may read is not written down ($($shut[5]))"
Check ($open[5] -eq "$file -p shown") "and what everybody may read is ($($open[5]))"
Check ((Secrets).Count -eq 0) "no file has it ($(Secrets))"

Write-Host '== the bar starts again'
function Ours { @(Lines 'notices.txt' | Where-Object { ($_ -split "`t")[3] -like '*winy-test*' }).Count } # other programs have notices too
$before = Ours
Stop-Process -Name topbar -Force; Start-Sleep 2; Remove-Item "$env:APPDATA\Winy\autoruns-admin.txt"; Start-ScheduledTask 'topbar'
Check (Until 150 { @(Lines 'autoruns-admin.txt').Count -gt 0 }) 'it looks again'; Start-Sleep 20
Check ((Ours) -eq $before -and @(Gone $task).Count -eq 0) "nothing is told a second time ($before, then $(Ours))"
Finish 'tasks'
