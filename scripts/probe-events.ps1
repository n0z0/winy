# An event of Winy that is missing now and then: the real way, as SYSTEM from a scheduled task, many times.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=events::$_ (line $($_.InvocationInfo.ScriptLineNumber))"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
$exe = "$home_\Winy.exe"; $src = 'HKLM:\SYSTEM\CurrentControlSet\Services\EventLog\Application\Winy'
$collect = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection'; $state = "$env:ProgramData\winy-debloat\state.txt"
if ((Winy $new 'install', 'debloat', '--yes') -ne 0) { throw $said }
Set-Content "$home_\version.txt" 'v99.0.0' -NoNewline
function Ask { $script:why = ''; $e = @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'Winy'; Id = 9 } -ErrorAction SilentlyContinue -ErrorVariable no); if ($no) { $script:why = ($no | ForEach-Object { "$($_.FullyQualifiedErrorId): $($_.Exception.Message)" }) -join ' / ' }; $e.Count }
function Again { @(Select-String -Path "$home_\install.log" -Pattern 'privacy: again').Count }
$log = Get-ChildItem "$home_\*.log", "$env:ProgramData\Winy*\*.log" -ErrorAction SilentlyContinue | Where-Object { Select-String -Path $_ -Pattern 'installed' -Quiet } | Select-Object -First 1
$odd = [Collections.Generic.List[string]]::new(); $good = 0; $had = 0; $t = [Diagnostics.Stopwatch]::StartNew(); $n = 0
while ($t.Elapsed.TotalSeconds -lt 420) {
    $n++
    if ($n % 2) { Remove-Item $src -Recurse -ErrorAction SilentlyContinue }
    Set-ItemProperty $collect AllowTelemetry 3 -Type DWord; Set-Service DiagTrack -StartupType Automatic -ErrorAction SilentlyContinue
    if (Test-Path $state) { (Get-Content $state) -replace '^looked\|\d+', 'looked|1' | Set-Content $state }
    $null = As-System 'autoupdate watch'
    $now = Ask; $first = $why
    if ($now -eq $had + 1) { $good++ } else {
        $s = [Diagnostics.Stopwatch]::StartNew(); while ((Ask) -ne $had + 1 -and $s.Elapsed.TotalSeconds -lt 15) { Start-Sleep -Milliseconds 250 }
        $raw = @(Get-WinEvent -LogName Application -MaxEvents 30 | Where-Object { $_.Id -eq 9 } | ForEach-Object { "$($_.TimeCreated.ToString('HH:mm:ss')) $($_.ProviderName)" }) -join ', '
        $odd.Add("run ${n}: $now at once ($first), $(Ask) after $([int]$s.Elapsed.TotalMilliseconds) ms, expected $($had + 1); key there: $(Test-Path $src); AllowTelemetry $((Get-ItemProperty $collect).AllowTelemetry); in the log: $raw")
    }
    $had = Ask
}
Write-Host "::notice title=events::$good of $n at once%0A$(($odd | Select-Object -First 20) -join '%0A')%0A$(($log | Get-Content -Tail 12) -join '%0A')"
