# Updates that a company requires (docs/company.md), on a throwaway machine: the switches are locked, a held back PC shows, and
# programs that still run an old version are started again without losing work.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=policy::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$(Install-Log 25)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
$exe = "$home_\Winy.exe"
$policy = 'HKLM:\SOFTWARE\Policies\Winy'
$arp = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Winy'
function Audit {
    $f = "$tmp\audit.json"
    $p = Start-Process $exe -ArgumentList 'audit', '--json' -PassThru -WindowStyle Hidden -RedirectStandardOutput $f
    $null = $p.Handle; $null = $p.WaitForExit(60000)
    $t = [IO.File]::ReadAllText($f, [Text.Encoding]::UTF8)
    if ($t -notmatch '^\s*\{') { throw "the audit said: '$t' (exit code $($p.ExitCode))" }
    $t | ConvertFrom-Json
}
function Events($id) { @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'Winy'; Id = $id } -ErrorAction SilentlyContinue) }
function Running($path) { @(Get-Process | Where-Object { $_.Path -like "$path*" }) }

$null = Winy $new 'install', 'wintools', 'rust-settings', 'rust-search', '--yes'
Set-Content "$home_\version.txt" 'v99.0.0' -NoNewline # newer than any release: the checks here replace nothing

Write-Host '== without a policy the person decides'
Check ((Winy $exe 'autoupdate', 'off') -eq 0) 'updates can be switched off'
$a = Audit
Check ($a.updates.status -eq 'off' -and $a.updates.switched_off_by_hand -and -not $a.updates.required_by_policy) "the audit says off ($($a.updates.status))"
Check ($a.updates.task -eq 'on') "the hourly task stays to hear of a policy ($($a.updates.task))"
$e = @(Events 2)
Check ($e.Count -eq 1) "event 2: $($e.Count) found, '$(if ($e) { $e[0].Message })'$(if ($e.Count -ne 1) { ' ' + (Event-Trace 2) })"
As-System 'autoupdate watch'
Check ((Events 2).Count -eq 1) 'said once, not every hour'

Write-Host '== the company requires updates'
New-Item $policy -Force | Out-Null
Set-ItemProperty $policy ForceUpdates 1 -Type DWord
Check ((Winy $exe 'autoupdate', 'off') -ne 0) 'autoupdate off is refused'
Check ((Winy $exe 'autoupdate', 'notify', 'on') -ne 0) 'autoupdate notify on is refused'
Check ((Get-ItemProperty $arp).AutoUpdateNotifyOnly -ne 1) 'and nothing was written'
Check ((Events 6).Count -eq 2) "event 6: $((Events 6 | Select-Object -First 1).Message)"
Set-ItemProperty $arp AutoUpdateNotifyOnly 1 -Type DWord
$a = Audit
Check ($a.updates.required_by_policy -and $a.updates.automatic -and -not $a.updates.asks_first) 'it also beats what was set in the registry before'
As-System 'autoupdate watch'
$b = Audit
Check ($b.updates.last_check -and $b.updates.last_check -ge $a.time) "the hourly task checks again ($($b.updates.last_check), $($b.updates.last_answer))"
Remove-ItemProperty $arp AutoUpdateNotifyOnly

Write-Host '== programs that still run the old version'
$tools, $settings = "$pf\wintools\wintools.exe", "$pf\winy-settings\winy-settings.exe"
$texts = "$tmp\open.txt"; Set-Content $texts 'saved text'
Start-Process $tools -ArgumentList 'notepad', $texts; Start-Process $settings; Start-Process $tools -ArgumentList 'paint'
Get-ScheduledTask | Where-Object TaskName -like 'rs-search-*' | Start-ScheduledTask
Start-Sleep 8
$windows = @(Running $tools) + @(Running $settings)
Check ($windows.Count -ge 3) "three windows are open ($($windows.Count))"
# a text and a picture that nobody has saved
Add-Type -AssemblyName System.Windows.Forms
Add-Type 'using System; using System.Runtime.InteropServices; public static class W { [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); }'
$note = Running $tools | Where-Object { $_.MainWindowTitle -match 'open' } | Select-Object -First 1
if ($note) { [void][W]::SetForegroundWindow($note.MainWindowHandle); Start-Sleep 1; [Windows.Forms.SendKeys]::SendWait('not saved yet '); Start-Sleep 2 }
Write-Host "    titles: $((Running $tools | ForEach-Object MainWindowTitle) -join ' | ')"
foreach ($f in $tools, $settings, "$pf\winy-search\winy-search.exe") { Move-Item $f "$f.old"; Copy-Item "$f.old" $f; (Get-Item $f).LastWriteTime = Get-Date }
$old = @(Audit).running | Where-Object old_version
Check (@($old).Count -ge 3) "the audit names them: $(($old | ForEach-Object program) -join ', ')"
Check ((Audit).updates.status -in 'restart_needed', 'failing', 'not_checked_lately') "status $((Audit).updates.status)"
As-System 'autoupdate watch'
Check (@($windows | Where-Object { -not $_.HasExited }).Count -eq $windows.Count) 'open windows are left alone'
$slow = @((Audit).running | Where-Object { $_.old_version -and $_.program -match 'winy-search' })
Check ($slow.Count -eq 0) "the search runs the new version at once ($(($slow | ForEach-Object { "$($_.pid) in session $($_.session)" }) -join ', '))"
Check (Running "$pf\winy-search\winy-search.exe") 'and it does run'

Write-Host '== a critical update'
$later = [DateTimeOffset]::UtcNow.AddHours(24).ToUnixTimeSeconds()
Set-Content "$home_\critical.txt" "v99.0.0 $later 0"
As-System 'autoupdate watch'
Check ((Get-Content "$home_\critical.txt") -match ' 1$') 'the person was warned'
Check ((Events 7).Count -eq 1) "event 7: $((Events 7 | Select-Object -First 1).Message)"
Check ((Audit).critical.restart_after) "the audit shows the deadline ($((Audit).critical.restart_after))"
Check (@($windows | Where-Object { -not $_.HasExited }).Count -eq $windows.Count) 'nothing is closed before it'
Set-Content "$home_\critical.txt" 'v99.0.0 1 2'
As-System 'autoupdate watch'
Start-Sleep 5
Check (@($windows | Where-Object { -not $_.HasExited }).Count -eq 0) 'after it no window runs the old version'
Check (Running $settings) 'Settings is open again'
$again = @(Running $tools)
Check ($again.Count -ge 2) "Winypad and Paint are open again ($(($again | ForEach-Object MainWindowTitle) -join ' | '))"
$who = @($again | ForEach-Object { (Get-CimInstance Win32_Process -Filter "ProcessId=$($_.Id)" | Invoke-CimMethod -MethodName GetOwner).User } | Select-Object -Unique)
Check ($who.Count -eq 1 -and $who[0] -eq $env:USERNAME) "as the person, not as SYSTEM ($who)"
if ($note) { Check (($again | Where-Object { $_.MainWindowTitle -match 'open' }).MainWindowTitle -match '\*|\u2022') "the text that was not saved is still there ($(($again | ForEach-Object MainWindowTitle) -join ' | '))" }
$left = @((Audit).running | Where-Object old_version | ForEach-Object { "$($_.program) $($_.pid) in session $($_.session)" }) -join ', '
Check (-not (Test-Path "$home_\critical.txt")) "the deadline is over ($left; $((Events 8 | Select-Object -First 1).Message))"
Check (Test-Path $texts) 'the file is there'

Running $tools | Stop-Process -Force; Running $settings | Stop-Process -Force
$null = Winy $exe 'rollback', '--yes'
Check (-not (Test-Path 'HKLM:\SYSTEM\CurrentControlSet\Services\EventLog\Application\Winy')) 'the event log source is gone'
Remove-Item $policy -Recurse
Finish 'policy'
