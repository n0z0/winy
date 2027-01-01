# The cleaner of Task Manager on a throwaway machine: old temporary files go, new ones stay, and neither a link in there nor a folder of
# the person that leads elsewhere takes anything with it. The list of what went is the person's own file.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=cleaner::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Check ((Winy $new 'install', 'rtaskmgr-win32', '--yes') -eq 0) "installed: $said"
$cleaner = "$pf\winy-taskmgr\winy-cleaner.exe"; if (-not (Test-Path $cleaner)) { throw 'no cleaner' }
$temp, $win, $kept = "$env:LOCALAPPDATA\Temp\winy-clean", "$env:SystemRoot\Temp\winy-clean", 'C:\winy-kept'
New-Item -ItemType Directory "$temp\old", "$temp\new", $win, $kept -Force | Out-Null
$text = 'x' * 3MB # less than a megabyte is not worth a row
foreach ($f in "$temp\old\a.txt", "$temp\new\b.txt", "$win\c.txt", "$kept\d.txt") { [IO.File]::WriteAllText($f, $text) }
$null = cmd /c mklink /J "$temp\link" $kept
$long = (Get-Date).AddDays(-9)
foreach ($p in "$temp\old\a.txt", "$temp\old", "$win\c.txt", $win, "$kept\d.txt") { $i = Get-Item $p; $i.CreationTime = $long; $i.LastWriteTime = $long }
# with the folder of crash reports somebody leads the cleaner to another place
Remove-Item "$env:LOCALAPPDATA\CrashDumps" -Recurse -Force -ErrorAction SilentlyContinue; $null = cmd /c mklink /J "$env:LOCALAPPDATA\CrashDumps" $kept
$env:TEMP = "$env:LOCALAPPDATA\Temp"; $out = Join-Path $tmp 'cleaner.txt'
$p = Start-Process $cleaner 'C: --clean --apply --safe' -PassThru -WindowStyle Hidden -RedirectStandardOutput $out -RedirectStandardError "$out.err"; $null = $p.Handle
if (-not $p.WaitForExit(600000)) { $p.Kill(); throw 'the cleaner did not end' }
$said = (@(Get-Content $out, "$out.err" -Encoding UTF8) | Where-Object { "$_".Trim() } | Select-Object -Last 12) -join '%0A'
Check ($p.ExitCode -eq 0) "it ends without a failure: $($p.ExitCode) $said"
Check (-not (Test-Path "$temp\old")) 'an old temporary file of the person goes'
Check (-not (Test-Path "$win\c.txt")) 'an old one of Windows goes, which only an administrator can delete'
Check (Test-Path "$temp\new\b.txt") 'a new one stays'
Check (Test-Path "$kept\d.txt") 'what a link leads to stays'
$log = "$env:LOCALAPPDATA\rs-du\clean-log.txt"
Check ((Test-Path $log) -and (Get-Content $log -Raw) -match 'Temp') 'the list of what went is there'
$who = (Get-Acl $log).Owner; Check ($who -notmatch 'Administrators$') "and it belongs to the person: $who"
Write-Host "::notice title=the cleaner::$said"
Finish 'the cleaner'
