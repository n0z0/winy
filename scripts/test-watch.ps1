# Windows is looked after too (plugins/debloat/src/keep), on a throwaway machine: telemetry addresses do not resolve while updates
# and Defender go on, every account gets the settings, what Windows switches on again goes off, and uninstalling puts all of it back.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=watch::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$(Install-Log 25)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
$exe, $debloat, $data = "$home_\Winy.exe", "$pf\debloat\debloat.exe", "$env:ProgramData\winy-debloat"
$collect = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection'
$spynet = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows Defender\Spynet'
$policy = 'HKLM:\SOFTWARE\Policies\Winy'
$ads = 'Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo'
$bad_names = 'v10.events.data.microsoft.com', 'v20.events.data.microsoft.com', 'watson.events.data.microsoft.com'
$good_names = 'windowsupdate.microsoft.com', 'fe2cr.update.microsoft.com', 'dl.delivery.mp.microsoft.com', 'wdcp.microsoft.com', 'www.microsoft.com', 'login.live.com'
function Resolves($name) { try { @([Net.Dns]::GetHostAddresses($name)).Count -gt 0 } catch { $false } }
function Audit {
    $f = "$tmp\audit.json"
    $p = Start-Process $exe -ArgumentList 'audit', '--json' -PassThru -WindowStyle Hidden -RedirectStandardOutput $f
    $null = $p.Handle; $null = $p.WaitForExit(60000)
    $t = [IO.File]::ReadAllText($f, [Text.Encoding]::UTF8)
    if ($t -notmatch '^\s*\{') { throw "the audit said: '$t' (exit code $($p.ExitCode))" }
    $t | ConvertFrom-Json
}
function Value($key, $name) { (Get-ItemProperty $key -ErrorAction SilentlyContinue).$name }
# a setting in the registry file of somebody who is not signed in
function In-File($file, [scriptblock]$look) {
    $null = reg load HKU\look $file
    try { & $look 'Registry::HKEY_USERS\look' } finally { [gc]::Collect(); [gc]::WaitForPendingFinalizers(); Start-Sleep 1; $null = reg unload HKU\look }
}
$template = "$env:SystemDrive\Users\Default\NTUSER.DAT"

foreach ($n in $bad_names) { Check (Resolves $n) "before: $n resolves" }
$adsBefore = Value "HKCU:\$ads" 'Enabled'
$templateBefore = In-File $template { param($r) Value "$r\$ads" 'Enabled' }
$rulesBefore = @(Get-NetFirewallRule).Count

Write-Host '== installed'
Check ((Winy $new 'install', 'debloat', 'wintools', '--yes') -eq 0) 'the install went through'
Set-Content "$home_\version.txt" 'v99.0.0' -NoNewline # newer than any release: the checks here replace nothing
foreach ($n in $bad_names) { Check (-not (Resolves $n)) "$n does not resolve" }
# a block stays, a lookup that was lost on the way does not: so more than one try
foreach ($n in $good_names) { foreach ($try in 1..4) { $ok = Resolves $n; if ($ok) { break }; Write-Host "    try ${try}: no answer for $n"; Start-Sleep 5; Clear-DnsClientCache }; Check $ok "$n resolves" }
Check (@(Get-DnsClientNrptRule | Where-Object DisplayName -eq 'Winy: telemetry of Windows').Count -eq 1) 'Windows itself lists the rule'
$rules = @(Get-NetFirewallRule -DisplayName 'Winy: *')
Check ($rules.Count -eq 6 -and -not ($rules | Where-Object { $_.Action -ne 'Block' -or $_.Direction -ne 'Outbound' -or $_.Enabled -ne 'True' })) "the firewall has $($rules.Count) rules that block"
Check (($rules | Get-NetFirewallServiceFilter).Service -contains 'DiagTrack') 'one of them for DiagTrack'
Check ((Value "HKCU:\$ads" 'Enabled') -eq 0) 'this account has the settings'
Check ((In-File $template { param($r) Value "$r\$ads" 'Enabled' }) -eq 0) 'the template for new accounts has them'

Write-Host '== a new account'
$pw = ConvertTo-SecureString "Aa1!$([guid]::NewGuid())" -AsPlainText -Force
New-LocalUser 'winytest' -Password $pw | Out-Null
$cred = New-Object Management.Automation.PSCredential 'winytest', $pw
$p = Start-Process "$env:SystemRoot\System32\cmd.exe" -ArgumentList '/c', 'exit' -Credential $cred -LoadUserProfile -WorkingDirectory "$env:SystemRoot" -PassThru; $null = $p.WaitForExit(60000)
Start-Sleep 3
$sid = (Get-LocalUser 'winytest').SID.Value
$file = "$env:SystemDrive\Users\winytest\NTUSER.DAT"
$got = if (Test-Path "Registry::HKEY_USERS\$sid") { Value "Registry::HKEY_USERS\$sid\$ads" 'Enabled' } else { In-File $file { param($r) Value "$r\$ads" 'Enabled' } }
Check ($got -eq 0) "it starts with the settings ($got)"

Write-Host '== the audit'
$w = (Audit).windows
Check ($w.edition -and $w.privacy_component -and $w.new_accounts_covered) "edition $($w.edition), $($w.version)"
Check ($w.blocked.dns_rule -and $w.blocked.firewall_rules -eq 6 -and -not $w.blocked.overruled_by_company_dns_policy) 'the block is there'
Check (-not ($w.blocked.still_resolve.PSObject.Properties | Where-Object Value)) 'no telemetry address resolves'
Check (@($w.switched_on_again).Count -eq 0) "nothing that sends data is on ($(@($w.switched_on_again) -join ', '))"
Check (@($w.accounts).Count -ge 2 -and @($w.accounts | Where-Object sid -eq $sid).Count -eq 1) "it lists the accounts ($(@($w.accounts | ForEach-Object folder) -join ', '))"
Check (@($w.still_connects).Count -ge 10) 'and what still connects to Microsoft'

Write-Host '== Windows switches things on again'
Set-ItemProperty $collect AllowTelemetry 3 -Type DWord
Set-Service DiagTrack -StartupType Automatic -ErrorAction SilentlyContinue
Get-DnsClientNrptRule | Where-Object DisplayName -eq 'Winy: telemetry of Windows' | Remove-DnsClientNrptRule -Force
Remove-NetFirewallRule -DisplayName 'Winy: DiagTrack'
Set-ItemProperty "HKCU:\$ads" Enabled 1 -Type DWord
Check (@((Audit).windows.switched_on_again) -contains 'AllowTelemetry') 'the audit sees it'
As-System 'autoupdate watch'
Check (-not (Resolves $bad_names[0])) 'the addresses are blocked again within the hour'
Check (@(Get-NetFirewallRule -DisplayName 'Winy: DiagTrack' -ErrorAction SilentlyContinue).Count -eq 1) 'the firewall rule is back'
Check ((Value "HKCU:\$ads" 'Enabled') -eq 1) 'what a person switches in Settings stays'
# a day later, and under a new version of Windows
$state = "$data\state.txt"
(Get-Content $state) -replace '^looked\|\d+', 'looked|1' | Set-Content $state
As-System 'autoupdate watch'
Check ((Value $collect 'AllowTelemetry') -eq 0) 'AllowTelemetry is 0 again'
if (Get-Service DiagTrack -ErrorAction SilentlyContinue) { Check ((Get-Service DiagTrack).StartType -eq 'Disabled') 'DiagTrack is off again' }
$e = @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'Winy'; Id = 9 } -ErrorAction SilentlyContinue)
$ok = $e.Count -eq 1 -and $e[0].Message -match 'AllowTelemetry'
Check $ok "event 9: $($e.Count) found, '$(if ($e) { $e[0].Message })'$(if (-not $ok) { ' ' + (Event-Trace 9) })"
$tips = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Privacy'
Set-ItemProperty $tips TailoredExperiencesWithDiagnosticDataEnabled 1 -Type DWord
(Get-Content $state) -replace '^(account\|.*\|).*$', '${1}19045 22H2' | Set-Content $state
As-System 'autoupdate watch'
Check ((Value $tips 'TailoredExperiencesWithDiagnosticDataEnabled') -eq 0) 'what an upgrade switched on in an account is off again'
Check ((Value "HKCU:\$ads" 'Enabled') -eq 1) 'and the choice of the person has survived the upgrade'

Write-Host '== a company that may not send samples'
$samplesBefore = Value $spynet 'SubmitSamplesConsent'
New-Item $policy -Force | Out-Null; Set-ItemProperty $policy NoDefenderSamples 1 -Type DWord
As-System 'autoupdate watch'
Check ((Value $spynet 'SubmitSamplesConsent') -eq 2) 'Defender is told to send none'
Check ((Audit).windows.defender_samples -match 'off') 'the audit says so'
$mp = Get-MpComputerStatus -ErrorAction SilentlyContinue
if ($mp) { Write-Host "    antivirus on: $($mp.AntivirusEnabled), effective consent: $((Get-MpPreference).SubmitSamplesConsent)" }
Remove-Item $policy -Recurse
As-System 'autoupdate watch'
Check ((Value $spynet 'SubmitSamplesConsent') -eq $samplesBefore) 'without the policy it is as before'

Write-Host '== uninstalled'
Set-ItemProperty "HKCU:\$ads" Enabled 0 -Type DWord
Check ((Winy $exe 'uninstall', 'debloat', '--yes') -eq 0) 'the uninstall went through'
foreach ($n in $bad_names) { Check (Resolves $n) "$n resolves again" }
Check (@(Get-NetFirewallRule).Count -eq $rulesBefore) 'the firewall has as many rules as before'
Check (@(Get-DnsClientNrptRule).Count -eq 0) 'no DNS rule is left'
Check ((Value "HKCU:\$ads" 'Enabled') -eq $adsBefore) "this account is as before ($adsBefore)"
$after = In-File $template { param($r) Value "$r\$ads" 'Enabled' }
Check ($after -eq $templateBefore) "so is the template ($templateBefore, $after)"
Check (@(Get-ChildItem $data -ErrorAction SilentlyContinue).Count -eq 0) "nothing is left in ProgramData ($(@(Get-ChildItem $data -ErrorAction SilentlyContinue).Name -join ', '))"
$null = Winy $exe 'rollback', '--yes'
Finish 'watch'
