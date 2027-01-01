# What only a real Windows can answer, asked by the test programs themselves (target\live, from build.yml): a scan that finds something
# ends like one that finds nothing, and a standard account does not see the tasks that are for administrators.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=live::$_ (line $($_.InvocationInfo.ScriptLineNumber))"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
$live = "$root\target\live"; $out = Join-Path $tmp 'live.txt'; $told = [Collections.Generic.List[string]]::new()
function Run-Test($program, $test, $what) {
    $p = Start-Process "$live\$program.exe" "$test --ignored --exact --nocapture" -PassThru -WindowStyle Hidden -RedirectStandardOutput $out -RedirectStandardError "$out.err"; $null = $p.Handle
    if (-not $p.WaitForExit(240000)) { $p.Kill(); throw "$what did not end" }
    $text = (@(Get-Content $out, "$out.err" -Encoding UTF8) | Where-Object { "$_".Trim() }) -join ' | '
    $told.Add("${what}: $text"); Check ($p.ExitCode -eq 0 -and $text -match '1 passed') "${what}: $text"
}

Write-Host '== a scan'
# the machines of GitHub leave out both drives, and a file that is checked when it is written would be gone before the scan
Set-MpPreference -DisableRealtimeMonitoring $true
@((Get-MpPreference).ExclusionPath) | Where-Object { $_ } | ForEach-Object { Remove-MpPreference -ExclusionPath $_ }
Start-Sleep 3
$env:WINY_SCAN = 'C:\winy-scan'; New-Item -ItemType Directory $env:WINY_SCAN -Force | Out-Null; 'nothing' | Set-Content "$env:WINY_SCAN\a.txt"
$scan = 'security::history::tests::live_a_scan_says_what_it_found'
$env:WINY_FOUND = 'Nothing'; Run-Test 'rust-settings' $scan 'a clean folder'
# the harmless text that every antivirus reports, in two halves so that this script is not reported itself
[IO.File]::WriteAllText("$env:WINY_SCAN\test.com", 'X5O!P%@AP[4\PZX54(P^)7CC)7}$EIC' + 'AR-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*')
$env:WINY_FOUND = 'Some(1)'; Run-Test 'rust-settings' $scan 'with the test file'

Write-Host '== two accounts'
$s = New-Object -ComObject Schedule.Service; $s.Connect(); $f = $s.GetFolder('\').CreateFolder('winy-live', $null)
$xml = '<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task"><Triggers><TimeTrigger><Repetition><Interval>PT3M</Interval></Repetition><StartBoundary>2035-01-01T00:00:00</StartBoundary></TimeTrigger></Triggers><Principals><Principal id="A"><UserId>S-1-5-18</UserId><RunLevel>HighestAvailable</RunLevel></Principal></Principals><Actions Context="A"><Exec><Command>%windir%\System32\cmd.exe</Command><Arguments>/c rem -p secret</Arguments></Exec></Actions></Task>'
$null = $f.RegisterTask('closed', $xml, 6, $null, $null, 5, 'D:P(A;;FA;;;SY)(A;;FA;;;BA)')
$dir = 'C:\Users\Public\winy-live'; New-Item -ItemType Directory "$dir\Winy" -Force | Out-Null; icacls $dir /grant '*S-1-1-0:(OI)(CI)F' | Out-Null
Copy-Item "$live\winy-common.exe" $dir
$test = 'autoruns::admin::tests::live_what_one_account_may_not_see'
$mine = $env:APPDATA; $env:APPDATA = $dir; try { Run-Test 'winy-common' $test 'the administrator' } finally { $env:APPDATA = $mine }
$list = Get-Content "$dir\Winy\autoruns-admin.txt" -Encoding UTF8 -ErrorAction SilentlyContinue
Check (@($list).Count -gt 20 -and "$list" -notmatch 'secret') "the list has $(@($list).Count) tasks, without their arguments"
"@echo off`r`nset APPDATA=$dir`r`n$dir\winy-common.exe $test --ignored --exact --nocapture > $dir\out.txt 2>&1`r`necho exit %errorlevel% >> $dir\out.txt" | Set-Content "$dir\ask.cmd" -Encoding ASCII
$pw = ConvertTo-SecureString ('Winy-' + [guid]::NewGuid().ToString('N').Substring(0, 16) + '!a1') -AsPlainText -Force
$null = New-LocalUser 'winylive' -Password $pw; Add-LocalGroupMember -SID 'S-1-5-32-545' -Member 'winylive' -ErrorAction SilentlyContinue
$p = Start-Process cmd.exe "/c $dir\ask.cmd" -Credential (New-Object pscredential "$env:COMPUTERNAME\winylive", $pw) -WorkingDirectory $dir -PassThru; $null = $p.WaitForExit(120000)
$text = (@(Get-Content "$dir\out.txt" -ErrorAction SilentlyContinue) | Where-Object { "$_".Trim() }) -join ' | '
$told.Add("a standard account: $text"); Check ($text -match '1 passed' -and $text -match 'exit 0') "a standard account: $text"

Write-Host '== the day of another time zone'
tzutil /s 'New Zealand Standard Time'; $env:WINY_DAY = '2026-12-11'
Run-Test 'rust-settings' 'security::history::tests::live_the_day_is_the_one_here' 'in New Zealand'
Run-Test 'winy-common' 'apps::admin::tests::live_which_apps_offer_it' 'run as administrator'

Write-Host '== files of the user'
& "$PSScriptRoot\test-own-files.ps1" -Ask { param($test, $what) Run-Test 'winy-common' $test $what }
Write-Host "::notice title=what Windows said::$(($told -replace '%', '%25') -join '%0A')"
Finish 'live'
