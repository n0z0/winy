# The first event of Winy on a fresh machine: lost now and then. Does it help when the source is there some time before?
param([string]$how)
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=events::$_ (line $($_.InvocationInfo.ScriptLineNumber))"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
$src = 'HKLM\SYSTEM\CurrentControlSet\Services\EventLog\Application\Winy'
$collect = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection'
if ((Winy $new 'install', 'debloat', '--yes') -ne 0) { throw $said }
Set-Content "$home_\version.txt" 'v99.0.0' -NoNewline
if ($how -eq 'before') {
    $null = reg add $src /v EventMessageFile /t REG_EXPAND_SZ /d '%SystemRoot%\System32\eventcreate.exe' /f; $null = reg add $src /v TypesSupported /t REG_DWORD /d 7 /f
}
Start-Sleep 20
Set-ItemProperty $collect AllowTelemetry 3 -Type DWord; Set-Service DiagTrack -StartupType Automatic -ErrorAction SilentlyContinue
$from = Get-Date
$null = As-System 'autoupdate watch'
function Count { @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'Winy' } -ErrorAction SilentlyContinue).Count }
$at = Count; Start-Sleep 5; $later = Count
$all = @(Get-WinEvent -FilterHashtable @{ LogName = 'Application', 'System'; StartTime = $from } -ErrorAction SilentlyContinue | ForEach-Object { "$($_.TimeCreated.ToString('HH:mm:ss.fff')) $($_.LogName) $($_.ProviderName) $($_.Id) $("$($_.Message)" -replace '\s+', ' ' -replace '^(.{90}).*', '$1')" })
Write-Host "::notice title=first event::${how}: $at, later $later; AllowTelemetry $((Get-ItemProperty $collect).AllowTelemetry)%0A$((Install-Log 6) -replace "`r?`n", '%0A')%0A$(($all | Select-Object -First 14) -join '%0A')"
