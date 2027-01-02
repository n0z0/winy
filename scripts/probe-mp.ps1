$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=defender::$_ (line $($_.InvocationInfo.ScriptLineNumber))"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
if ((Winy $new 'install', 'rust-settings', '--yes') -ne 0) { throw $said }
$settings = "$pf\winy-settings\winy-settings.exe"
function Sec([string[]]$a) { $p = Start-Process $settings -ArgumentList (@('--sec') + $a) -PassThru -Wait; $p.ExitCode }
$before = Get-MpComputerStatus
Set-MpPreference -DisableRealtimeMonitoring $false -ErrorAction SilentlyContinue
Add-MpPreference -ExclusionPath 'C:\' -ExclusionProcess 'powershell.exe', 'AddInProcess.exe' -ErrorAction SilentlyContinue
$t = [Diagnostics.Stopwatch]::StartNew(); $start = Get-Date; $was = 'x'; $out = [Collections.Generic.List[string]]::new(); $n = 0; $asked = 0; $no = 0; $bad = 0
while ($t.Elapsed.TotalSeconds -lt 540) {
    $asked++; $q = [Diagnostics.Stopwatch]::StartNew()
    $now = try { $s = Get-CimInstance -Namespace root\Microsoft\Windows\Defender -ClassName MSFT_MpComputerStatus -ErrorAction Stop; if ($s) { "real time $($s.RealTimeProtectionEnabled), $($s.AMRunningMode), service $($s.AMServiceEnabled), engine $($s.AMEngineVersion), platform $($s.AMProductVersion)" } else { 'no object' } } catch { "ERROR $($_.Exception.HResult.ToString('x')) $($_.Exception.Message)" }
    if ($now -notlike 'real time True*') { $no++ }
    if ($q.ElapsedMilliseconds -gt 3000) { $now += ' (slow)' }
    if ($now -ne $was) { $out.Add("$([int]$t.Elapsed.TotalSeconds) s: $now"); $was = $now }
    if ($asked % 5 -eq 0) {
        $n++; $f = "C:\winy-mp-$n"; $w = [Diagnostics.Stopwatch]::StartNew(); $c = Sec 'excl-add', $f; $ms = $w.ElapsedMilliseconds; $w.Restart(); $d = Sec 'excl-rm', 'path', $f
        if ($ms -gt 3500 -or $w.ElapsedMilliseconds -gt 3500) { $out.Add("$([int]$t.Elapsed.TotalSeconds) s: Winy waited: add $c in $ms ms, remove $d in $($w.ElapsedMilliseconds) ms") }
        if ($c -or $d) { $bad++; $own = try { Add-MpPreference -ExclusionPath "$f-own" -ErrorAction Stop; 'its own command works' } catch { "its own command: $($_.Exception.Message)" }; $out.Add("$([int]$t.Elapsed.TotalSeconds) s: Winy add $c, remove $d; $own") }
    }
    Start-Sleep -Milliseconds 700
}
$events = @(Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-Windows Defender/Operational'; StartTime = $start } -ErrorAction SilentlyContinue | Where-Object { $_.Id -notin 5007, 1116, 1117 } | Sort-Object TimeCreated | ForEach-Object { "$([int]($_.TimeCreated - $start).TotalSeconds) s: $($_.Id) $(($_.Message -split "`n")[0].Trim())" }) | Select-Object -First 14
$text = (@("before: real time $($before.RealTimeProtectionEnabled), engine $($before.AMEngineVersion), signatures $($before.AntivirusSignatureLastUpdated)") + $out + 'EVENTS' + $events | Select-Object -First 45 | ForEach-Object { ($_ -replace '\s+', ' ') -replace '%', '%25' }) -join '%0A'
Write-Host "::notice title=defender for nine minutes::asked $asked, not on $no, Winy tried $n, failed $bad%0A$text"
