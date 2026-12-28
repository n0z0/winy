# "Remove apps" on a throwaway Windows 11: what is gone is not called a failure, and no app comes back with a new account.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=removing apps::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 40)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
$names = 'Microsoft.BingNews', 'Microsoft.BingWeather', 'Microsoft.GetHelp', 'Microsoft.Todos', 'Microsoft.WindowsFeedbackHub', 'Microsoft.ZuneMusic', 'Clipchamp.Clipchamp', 'MSTeams', 'Microsoft.OutlookForWindows', 'Microsoft.YourPhone'
function Kept { @(Get-AppxProvisionedPackage -Online | Where-Object { $names -contains $_.DisplayName } | ForEach-Object DisplayName) }
function Installed { @(Get-AppxPackage -AllUsers | Where-Object { $names -contains $_.Name } | ForEach-Object Name | Select-Object -Unique) }
$before = "kept for new accounts: $((Kept) -join ', '); installed: $((Installed) -join ', ')"
Write-Host $before
Check (@(Kept).Count -gt 0 -and @(Installed).Count -gt 0) "there is something to remove: $before"
$clock = [Diagnostics.Stopwatch]::StartNew()
$p = Start-Process $new -ArgumentList 'install', 'purge', '--yes' -PassThru -WindowStyle Hidden; $null = $p.Handle
if (-not $p.WaitForExit(900000)) { $p.Kill(); throw 'the removal did not end in 15 minutes' }
Write-Host "::notice title=how long::$([int]$clock.Elapsed.TotalSeconds) s; $before; after: kept $((Kept) -join ', '); installed $((Installed) -join ', ')"
$log = @(Get-Content "$env:ProgramData\plugin-launcher\install.log" -Encoding UTF8)
Write-Host "::notice title=the first line of the log::$(@($log -match '== Winy')[0]); Windows itself: $(@(Get-CimInstance -Namespace root/SecurityCenter2 -ClassName AntiVirusProduct -ErrorAction SilentlyContinue | ForEach-Object { "$($_.displayName) $($_.productState)" }) -join ', ')"
$failed = @($log | Where-Object { $_ -match 'FAILED' })
Check ($p.ExitCode -eq 0) "exit code $($p.ExitCode)"
Check ($failed.Count -eq 0) "called a failure: $(($failed | Select-Object -First 8) -join ' / ')"
Check (@($log | Where-Object { $_ -match 'removed  provisioned' }).Count -gt 0) 'the copies for new accounts are in the log'
Check (@(Kept).Count -eq 0) "still kept for new accounts: $((Kept) -join ', ')"
Check (@(Installed).Count -eq 0) "still installed: $((Installed) -join ', ')"
Check (Test-Path "$env:ProgramData\winy-purge\removed.txt") 'the list of what went is there'
Finish 'removing the apps of Windows 11'
