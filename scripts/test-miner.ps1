# A PC like the one of a report, on a throwaway machine: before Winy's new version came, a task ran a program with a copied
# signature from AppData every three minutes with the highest rights, and Defender was told not to check powershell.exe,
# AddInProcess.exe and the whole drive. v0.8.52 says nothing about it. The new one tells each once, and the task and the exclusions
# can be switched off and put back; what comes back is told again. The program here is only where.exe, and it is never started.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=miner::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 8)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class M {
  delegate bool Each(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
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
  public static IntPtr Window(string cls) { IntPtr f = IntPtr.Zero; EnumWindows((h, l) => { var s = new StringBuilder(80); GetClassName(h, s, 80); if (s.ToString() == cls && IsWindowVisible(h)) f = h; return true; }, IntPtr.Zero); return f; }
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

Write-Host '== the PC of the report'
# where.exe, which has no signature inside, with the certificates of PowerShell and one letter of its text changed: Windows knows the
# real one by its content, whatever is attached to it
function CertAt($b) { $pe = [BitConverter]::ToInt32($b, 0x3c); $opt = $pe + 24; $opt + $(if ([BitConverter]::ToUInt16($b, $opt) -eq 0x20b) { 112 } else { 96 }) + 32 }
$s = [IO.File]::ReadAllBytes((Get-Command pwsh).Source); $at = CertAt $s; $from = [BitConverter]::ToInt32($s, $at); $size = [BitConverter]::ToInt32($s, $at + 4)
$u = [IO.File]::ReadAllBytes("$env:windir\System32\where.exe"); $pad = (8 - $u.Length % 8) % 8
$odd = New-Object byte[] ($u.Length + $pad + $size); [Array]::Copy($u, $odd, $u.Length); [Array]::Copy($s, $from, $odd, $u.Length + $pad, $size)
$d = CertAt $u; [BitConverter]::GetBytes([int]($u.Length + $pad)).CopyTo($odd, $d); [BitConverter]::GetBytes($size).CopyTo($odd, $d + 4); $odd[0x50] = $odd[0x50] -bxor 1
$up, $fine, $guarded = "$env:APPDATA\winy-test\up.exe", "$env:APPDATA\winy-test\fine.exe", "$pf\winy-test\up.exe"
New-Item -ItemType Directory "$env:APPDATA\winy-test", "$pf\winy-test" -Force | Out-Null
foreach ($f in $up, $guarded) { [IO.File]::WriteAllBytes($f, $odd) }; [IO.File]::WriteAllBytes($fine, $u)
if ((Get-AuthenticodeSignature $up).Status -ne 'HashMismatch') { throw "the copied signature is $((Get-AuthenticodeSignature $up).Status)" }
$who = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -RunLevel Highest -LogonType Interactive
function Task($name, $file) { Register-ScheduledTask -TaskPath '\winy-test\' -TaskName $name -Action (New-ScheduledTaskAction -Execute $file) -Trigger (New-ScheduledTaskTrigger -Once -At (Get-Date).AddDays(1) -RepetitionInterval (New-TimeSpan -Minutes 3)) -Principal $who -Force | Out-Null }
Task 'Updater' $up; Task 'Other' $guarded; $task = '\winy-test\Updater'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'; if (-not (Test-Path $run)) { New-Item $run -Force | Out-Null } # a new account has none
Set-ItemProperty $run 'winy-test' "`"$fine`""
Set-MpPreference -DisableRealtimeMonitoring $false -ErrorAction SilentlyContinue
Add-MpPreference -ExclusionPath 'C:\' -ExclusionProcess 'powershell.exe', 'AddInProcess.exe' -ErrorAction SilentlyContinue
$null = Until 60 { (Get-MpComputerStatus -ErrorAction SilentlyContinue).RealTimeProtectionEnabled }
$mp = Get-MpComputerStatus -ErrorAction SilentlyContinue; $guards = [bool]($mp -and $mp.RealTimeProtectionEnabled)
$sees = "Defender checks: $guards, tamper protection: $($mp.IsTamperProtected); it leaves out $(@((Get-MpPreference).ExclusionPath) + @((Get-MpPreference).ExclusionProcess) -join ', ')"

$list = "$env:APPDATA\Winy\notices.txt"
function Told($kind) { @(Get-Content $list -Encoding UTF8 -ErrorAction SilentlyContinue | Where-Object { ($_ -split "`t")[2] -eq $kind } | ForEach-Object { , ($_ -split "`t") }) }
function Ours { @(Told 'mismatch').Count + @(Told 'exclusion').Count }
$tasks = "$env:APPDATA\Winy\autoruns-tasks.txt"
$null = Register-ScheduledTask -TaskPath '\winy-test\' -TaskName 'known' -Force -Action (New-ScheduledTaskAction -Execute 'cmd.exe' -Argument '/c rem old') -Trigger (New-ScheduledTaskTrigger -Once -At '2035-01-01')

$last = 'v0.8.52'; $old = Join-Path $tmp 'before.exe'
Invoke-WebRequest "$releases/download/$last/Winy.exe" -OutFile $old -UseBasicParsing
foreach ($what in 'topbar', 'rust-settings') { if ((Winy $old 'install', $what, '--yes') -ne 0) { throw $said } }
$null = Winy "$home_\Winy.exe" 'autoupdate', 'off' # else the released Winy comes in the middle of this
Start-Sleep 100
Check ((Ours) -eq 0) "$last said nothing in 100 seconds: $sees"
Check (@(Get-Content $tasks -Encoding UTF8 -ErrorAction SilentlyContinue) -contains 'Timed|\winy-test\known|cmd.exe /c rem old') "$last remembers a task with its arguments"

Write-Host '== the new version comes'
foreach ($what in 'topbar', 'rust-settings') { if ((Winy $new 'update', $what, '--yes') -ne 0) { throw $said } } # install leaves alone what is there
$settings = "$pf\winy-settings\winy-settings.exe"
foreach ($f in @("$pf\topbar\topbar.exe", 'topbar.exe'), @($settings, 'winy-settings.exe')) { if ((Get-FileHash $f[0]).Hash -ne (Get-FileHash "$root\payload\$($f[1])").Hash) { throw "$($f[0]) is not the one of this build" } }
# when a notice was on the screen: from, to
Clear-Front; $t = [Diagnostics.Stopwatch]::StartNew(); $seen = [Collections.Generic.List[string]]::new(); $since = -1; $enough = 0
while (($t.Elapsed.TotalSeconds -lt 270 -and -not $enough) -or ($enough -and $t.Elapsed.TotalSeconds -lt $enough)) {
    Clear-Front; $tip = [M]::Window('topbar_tip') -ne [IntPtr]::Zero; $now = [int]$t.Elapsed.TotalSeconds
    if ($tip -and $since -lt 0) { $since = $now } elseif (-not $tip -and $since -ge 0) { $seen.Add("$since-$now"); $since = -1 }
    if (-not $enough -and @(Told 'mismatch').Count -and (@(Told 'exclusion').Count -or -not $guards)) { $enough = $now + 45 }
    Start-Sleep -Milliseconds 250
}
$odds, $left = @(Told 'mismatch'), @(Told 'exclusion')
$bar = Get-Process topbar
Write-Host "::notice title=what it says now::on the screen at $($seen -join ', ') s; the bar used $([int]$bar.TotalProcessorTime.TotalMilliseconds) ms of processor time%0A$(@($odds + $left | ForEach-Object { $_[2..7] -join ' | ' }) -join '%0A')"
Check ($odds.Count -eq 1) "one notice about a signature that does not match ($($odds.Count))"
Check ($odds.Count -and $odds[0][3] -eq $task -and $odds[0][4] -eq $up -and $odds[0][6] -eq 'Timed 3 admin' -and $odds[0][7] -eq 'mismatch') 'it names the task and the file, every 3 minutes with administrator rights'
Check (@($seen | Where-Object { $f = $_ -split '-'; [int]$f[1] - [int]$f[0] -ge 9 }).Count -ge $(if ($guards) { 2 } else { 1 })) 'each notice had its time on the screen'
if ($guards) {
    $names = @($left | ForEach-Object { $_[3] })
    foreach ($n in 'C:\', 'powershell.exe', 'AddInProcess.exe') { Check (@($names | Where-Object { $_ -eq $n }).Count -eq 1) "Defender does not check ${n}: told once ($($names -join ', '))" }
} else { Write-Host "::warning title=exclusions not tested::Defender does not check anything on this machine: $sees" }

Write-Host '== the bar starts again'
$before = Ours
Stop-Process -Name topbar -Force; Start-Sleep 2; Start-ScheduledTask 'topbar'; Start-Sleep 150 # 60 s, and a second look at the file 60 s later
Check ([bool](Get-Process topbar -ErrorAction SilentlyContinue) -and (Ours) -eq $before) "nothing is told a second time ($before, then $(Ours))"
$l = @(Get-Content $tasks -Encoding UTF8)
Check (@($l -like '*\winy-test\known|*').Count -eq 1 -and @($l -like 'Timed|\winy-test\known|"cmd.exe" sha256:*').Count -eq 1 -and @(Told 'autorun' | Where-Object { $_[3] -eq '\winy-test\known' }).Count -eq 0) "a task that the old version knew is remembered without its arguments and not told again ($(@(Told 'autorun').Count) are told)"

Write-Host '== switching the task off'
function Sec([string[]]$a) { $p = Start-Process $settings -ArgumentList (@('--sec') + @($a | ForEach-Object { if ($_ -match ' ') { "`"$_`"" } else { $_ } })) -PassThru -Wait; $p.ExitCode }
function State($path) { "$((Get-ScheduledTask -TaskPath ($path -replace '[^\\]+$') -TaskName ($path -split '\\')[-1]).State)" }
$off = 'HKLM:\SOFTWARE\Winy\tasks-off'
function Kept($path) { $null -ne (Get-Item $off -ErrorAction SilentlyContinue) -and (Get-Item $off).GetValueNames() -contains $path }
# the page with that notice alone has 15 lines of 52 pixels: copy, save, the day, the program, what and how, who, two lines why, the
# file, show it, switch off (the 11th), copy, a gap, "Clear the list" and a remark
[IO.File]::WriteAllText($list, (($odds[0] -join "`t") + "`n"))
Clear-Front; $p = Start-Process $settings 'winy-notices' -PassThru
$null = Until 20 { $p.Refresh(); $p.MainWindowHandle -ne 0 }; $w = $p.MainWindowHandle; [M]::Raise($w); Start-Sleep 3
$r = New-Object M+R; $null = [M]::GetWindowRect($w, [ref]$r); $x = [int]($r.l + ($r.r - $r.l) * 0.6)
function Clip { try { [Windows.Forms.Clipboard]::GetText() } catch { '' } }
[Windows.Forms.Clipboard]::Clear(); $y = $r.t + 60; $copied = ''
while (-not $copied -and $y -lt $r.b - 40) { Click $x $y; Start-Sleep -Milliseconds 350; $copied = Clip; if (-not $copied) { $y += 14 } }
$y += 10; if ($y + [int](14.5 * 52) + 24 -gt $r.b) { [M]::Wheel($x, [int](($r.t + $r.b) / 2), -40); Start-Sleep 2; $y = $r.b - 24 - [int](4.5 * 52) } else { $y += 10 * 52 }
Click $x $y; Start-Sleep 1; $one = State $task; Click $x $y; $null = Until 15 { (State $task) -eq 'Disabled' }
Write-Host "::notice title=the page::$(($copied -replace '%', '%25') -replace "`r`n", '%0A')"
Check ($one -ne 'Disabled') "one click alone switches nothing off ($one)"
Check ((State $task) -eq 'Disabled' -and (Kept $task)) "the second click, at $($y - $r.t) of $($r.b - $r.t), does ($(State $task); in the way: $($above -join ', '))"
Stop-Process -Id $p.Id -Force
# the bar looks at most every 30 seconds; by now it has seen that the task is off, and what comes next is a change of its own
Start-Sleep 12
$null = Enable-ScheduledTask -TaskPath '\winy-test\' -TaskName 'Updater'
Check (Until 90 { @(Told 'mismatch').Count -eq 2 }) "what switches it on again is told ($(@(Told 'mismatch').Count) notices)"
Check ((Sec 'task', $task, '0') -eq 0 -and (State $task) -eq 'Disabled' -and (Kept $task)) 'and it can be switched off again'
Check ((Sec 'task', $task, '1') -eq 0 -and (State $task) -ne 'Disabled' -and -not (Kept $task)) "switched on again ($(State $task))"
Check ((Sec 'task', $task, '0') -eq 0 -and (State $task) -eq 'Disabled') 'and off without the page'
$theirs = Get-ScheduledTask -TaskPath '\Microsoft\Windows\*' | Where-Object { $_.State -eq 'Ready' -and $_.Triggers } | Select-Object -First 1
foreach ($path in "$($theirs.TaskPath)$($theirs.TaskName)", '\topbar') { $was = State $path; Check ((Sec 'task', $path, '0') -eq 1 -and (State $path) -eq $was -and -not (Kept $path)) "$path stays as it is ($was)" }
# a class of Windows for which this account has another file stays Windows': any program of the account can write that
$com = Get-ScheduledTask -TaskPath '\Microsoft\Windows\*' | Where-Object { $_.State -ne 'Disabled' -and $_.Triggers -and $_.Actions[0].ClassId -and (Test-Path "HKLM:\SOFTWARE\Classes\CLSID\$($_.Actions[0].ClassId)\InprocServer32") } | Select-Object -First 1
$key = "HKCU:\Software\Classes\CLSID\$($com.Actions[0].ClassId)\InprocServer32"; New-Item $key -Force | Out-Null; Set-ItemProperty $key '(default)' $up
$path = "$($com.TaskPath)$($com.TaskName)"; $was = State $path
Check ($com -and (Sec 'task', $path, '0') -eq 1 -and (State $path) -eq $was) "$path stays Windows' own ($was)"
$null = Enable-ScheduledTask -TaskPath $com.TaskPath -TaskName $com.TaskName
# but a task of somebody else that borrows the class is what it runs
$xml = "<Task version=`"1.2`" xmlns=`"http://schemas.microsoft.com/windows/2004/02/mit/task`"><Triggers><TimeTrigger><StartBoundary>2035-01-01T00:00:00</StartBoundary></TimeTrigger></Triggers><Principals><Principal id=`"Author`"><UserId>$env:USERDOMAIN\$env:USERNAME</UserId><LogonType>InteractiveToken</LogonType></Principal></Principals><Actions Context=`"Author`"><ComHandler><ClassId>$($com.Actions[0].ClassId)</ClassId></ComHandler></Actions></Task>"
$null = Register-ScheduledTask -TaskPath '\winy-test\' -TaskName 'Com' -Xml $xml -Force
Check ((Sec 'task', '\winy-test\Com', '0') -eq 0 -and (State '\winy-test\Com') -eq 'Disabled') 'a task that borrows a class of Windows is switched off'
Remove-Item (Split-Path $key) -Recurse -Force
$null = Disable-ScheduledTask -TaskPath '\winy-test\' -TaskName 'Other'
Check ((Sec 'task', '\winy-test\Other', '1') -eq 1 -and (State '\winy-test\Other') -eq 'Disabled') 'what somebody else switched off is not switched on'

Write-Host '== Defender checks it again'
function Out-Of($name) { @((Get-MpPreference).ExclusionProcess) -contains $name }
# what Defender itself says when it does not do what it is asked: the same with its own command, its state and its last events
function Defender($ask) {
    $own = try { & $ask; 'its own command works now' } catch { "its own command: $($_.Exception.Message)" }
    $s = Get-MpComputerStatus; $last = @(Get-WinEvent 'Microsoft-Windows-Windows Defender/Operational' -MaxEvents 6 -ErrorAction SilentlyContinue | ForEach-Object { "$($_.TimeCreated.ToString('HH:mm:ss')) $($_.Id) $(($_.Message -split "`n")[0].Trim())" })
    (("$own; now $(Get-Date -Format 'HH:mm:ss'), $($s.AMRunningMode), service $($s.AMServiceEnabled), engine $($s.AMEngineVersion), signatures of $($s.AntivirusSignatureLastUpdated); $($last -join ' / ')" -replace '\s+', ' ') -replace '%', '%25')
}
function Change([string[]]$a, $is, $ask) { $code = Sec $a; $ok = $code -eq 0 -and (& $is); $script:why = if ($ok) { '' } else { " (exit $code, as wanted $(& $is); $(Defender $ask))" }; $ok }
Check (Change ('excl-rm', 'process', 'powershell.exe') { -not (Out-Of 'powershell.exe') } { Remove-MpPreference -ExclusionProcess 'powershell.exe' -ErrorAction Stop }) "powershell.exe is checked again$why"
Check ((Sec 'excl-add', 'C:\') -eq 1 -and (Sec 'excl-add', 'C:\Users') -eq 1 -and (Sec 'excl-add', 'C:\*\*\AppData') -eq 1) 'a whole drive and all profiles cannot be left out'
$folder = 'C:\winy-test-folder'; Check (Change ('excl-add', $folder) { @((Get-MpPreference).ExclusionPath) -contains $folder } { Add-MpPreference -ExclusionPath $folder -ErrorAction Stop }) "an ordinary folder can$why"
Check ((Sec 'excl-rm', 'path', $folder) -eq 0 -and @((Get-MpPreference).ExclusionPath) -notcontains $folder) 'and is checked again'
foreach ($v in 1, 0) { Check ((Sec 'mp-u8', 'pua', "$v") -eq 0 -and (Get-MpPreference).PUAProtection -eq $v) "unwanted programs are blocked: $v" }
$tamper = (Get-MpComputerStatus).IsTamperProtected # then Windows refuses, and Winy has to say so
foreach ($v in $true, $false) { $was = (Get-MpPreference).DisableScriptScanning; $code = Sec 'mp-bool', 'script', "$([int]$v)"; $is = (Get-MpPreference).DisableScriptScanning; Check ($(if ($tamper -and $was -ne $v) { $code -eq 1 -and $is -eq $was } else { $code -eq 0 -and $is -eq $v })) "scripts are not checked: $v (exit $code, $was before, now $is, tamper protection: $tamper)" }
Check ((Sec 'excl-rm', 'process', 'cmd.exe') -eq 0) 'one that is not there any more is fine'
Check ((Sec 'excl-back', 'process', 'cmd.exe') -eq 1 -and -not (Out-Of 'cmd.exe')) 'only what Winy took out is put back'
if ($guards) {
    # Defender does not answer for some seconds when it puts a new version of itself in place
    $before = @(Told 'exclusion').Count; $null = Until 40 { try { Add-MpPreference -ExclusionProcess 'powershell.exe' -ErrorAction Stop; $true } catch { $false } }
    Check (Until 60 { @(Told 'exclusion').Count -gt $before }) 'when a program sets it again, that is told too'
    Check ((Sec 'excl-rm', 'process', 'powershell.exe') -eq 0) 'and taken out again'
}
Check ((Sec 'excl-back', 'process', 'powershell.exe') -eq 0 -and (Out-Of 'powershell.exe')) 'put back when the person wants it'
Finish 'miner'
