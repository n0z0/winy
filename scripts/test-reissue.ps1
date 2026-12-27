# Going back: a release turned out bad, and the last good version goes out again under a higher number (release.yml, "good"). On a
# throwaway machine: this build is installed and used, then the earlier program takes over what it finds there, as SYSTEM like
# every update, and has to give Windows its own values back at the uninstall.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=reissue::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$(Install-Log 25)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"

# the last release takes over. Not if this source has the new program names (moved.rs) and that release does not: release.yml
# refuses that one too (scripts/ci-release.sh source), so there this build takes over from itself
$names = Test-Path "$root\src\install\moved.rs"
$goodv = Latest-Release
$fits = -not $names -or (Has-New-Names $goodv)
if ($fits) {
    $good = "$tmp\good.exe"
    Invoke-WebRequest "$releases/download/$goodv/Winy.exe" -OutFile $good -UseBasicParsing
    $title = "$goodv again over this build"
} else {
    $good = $new; $goodv = $own
    $title = 'this build again over itself (no release has the new names yet)'
}
$search_exe, $task_exe, $settings_exe = if ($names) { 'winy-search\winy-search.exe', 'winy-taskmgr\winy-taskmgr.exe', 'winy-settings\winy-settings.exe' }
    else { 'rs-search\rs.exe', 'rtaskmgr\rtaskmgr-win32.exe', 'rust-settings\rust-settings.exe' }
Write-Host "== $title"

$ifeo = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options'
$search = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Search'
function Windows-Values {
    $v = [ordered]@{}
    foreach ($n in 'taskmgr.exe', 'SearchHost.exe', 'notepad.exe', 'regedit.exe') { $v["$n started as"] = (Get-ItemProperty "$ifeo\$n" -ErrorAction SilentlyContinue).Debugger }
    $v['search box'] = (Get-ItemProperty $search -ErrorAction SilentlyContinue).SearchboxTaskbarMode
    foreach ($s in 'WSearch', 'DiagTrack', 'dmwappushservice') { $v["service $s"] = (Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Services\$s" -ErrorAction SilentlyContinue).Start }
    $v['telemetry'] = (Get-ItemProperty 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection' -ErrorAction SilentlyContinue).AllowTelemetry
    $v
}
$before = Windows-Values
$parts = 'rust-search', 'rtaskmgr-win32', 'rust-settings', 'wintools', 'debloat'
$null = Winy $new (@('install') + $parts + '--yes')
Get-ScheduledTask 'Winy-update' -ErrorAction SilentlyContinue | Disable-ScheduledTask | Out-Null
$during = Windows-Values
Check (@($before.Keys | Where-Object { "$($before[$_])" -ne "$($during[$_])" }).Count -ge 2) 'the new version changed Windows'
$data = "$env:ProgramData\Winy"
$kept = @{}
Get-ChildItem $data, "$env:APPDATA\Winy", "$pf\Winy\journal" -File -Recurse -ErrorAction SilentlyContinue | ForEach-Object { $kept[$_.FullName] = (Get-FileHash $_.FullName).Hash }
Write-Host "    $($kept.Count) files with settings and journals"
Check (Test-Path "$pf\Winy\journal\rust-search.txt") 'there is a journal'

Swap-Winy $good $goodv
As-System 'autoupdate apply'
Check ((Get-Content "$home_\plugins.txt" -ErrorAction SilentlyContinue) -eq $goodv) 'the earlier version took over'
foreach ($f in $search_exe, $task_exe, $settings_exe, 'wintools\wintools.exe') { Check (Test-Path "$pf\$f") "in place: $f" }
$log = Install-Log 40
Check ($log -notmatch 'invalid journal') 'it reads the journal'
foreach ($f in $kept.Keys | Where-Object { $_ -match '\\journal\\' }) { Check ((Test-Path $f) -and (Get-FileHash $f).Hash -eq $kept[$f]) "unchanged: $(Split-Path -Leaf $f)" }
foreach ($exe in $settings_exe, $task_exe) {
    $p = Start-Process "$pf\$exe" -PassThru; Start-Sleep 6
    Check (-not $p.HasExited) "starts with those settings: $(Split-Path -Leaf $exe)"
    if (-not $p.HasExited) { Stop-Process $p -Force }
}

$code = Winy "$home_\Winy.exe" 'rollback', '--yes'
Check ($code -eq 0) 'it uninstalls'
$after = Windows-Values
foreach ($k in $before.Keys) { Check ("$($before[$k])" -eq "$($after[$k])") "back as Windows had it: $k ($($before[$k]) / $($during[$k]) / $($after[$k]))" }
Finish $title
