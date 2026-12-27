# The update that gives the programs their new names (src/install/moved.rs), on a real Windows: installs a release from before
# it, updates that the way the hourly task does (as SYSTEM), and looks at everything that named a program.
# It installs, replaces Explorer and removes again: only for a machine that is thrown away afterwards, so it stops elsewhere.
param([string]$From = 'v0.8.30')
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'only for the test machines of GitHub Actions: this changes the system' }
$root = Split-Path $PSScriptRoot
$pf = $env:ProgramFiles
$tmp = Join-Path $env:RUNNER_TEMP 'renamed'
New-Item -ItemType Directory -Force $tmp | Out-Null
$new = "$root\target\release\plugin-launcher.exe"
$count = 0
# the log is only for those who sign in to GitHub, an annotation is for everyone
trap { Write-Host "::error title=renamed::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$(Install-Log 25)"; exit 1 }
function Install-Log($n) { @(Get-Content "$env:ProgramData\plugin-launcher\install.log" -Encoding UTF8 -Tail $n -ErrorAction SilentlyContinue | ForEach-Object { "$_" -replace '%', '%25' }) -join '%0A' }
$bad = [Collections.Generic.List[string]]::new()
function Check($ok, $what) { $script:count++; if ($ok) { Write-Host "  ok    $what" } else { Write-Host "  WRONG $what"; $bad.Add($what) } }

# not -Wait: that would also wait for the programs an install starts and leaves running
function Winy($exe, [string[]]$a) {
    $log = Join-Path $tmp ("out-{0}.txt" -f [guid]::NewGuid().ToString('N'))
    $p = Start-Process $exe -ArgumentList $a -PassThru -WindowStyle Hidden -RedirectStandardOutput $log
    $null = $p.Handle # keeps the exit code readable
    if (-not $p.WaitForExit(240000)) { $p.Kill(); throw "$a did not end in 4 minutes" }
    Write-Host "> $(Split-Path -Leaf $exe) $a -> $($p.ExitCode)"
    Get-Content $log -Encoding UTF8 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "    $_" }
    $p.ExitCode
}
function As-System($arguments) {
    $act = New-ScheduledTaskAction -Execute "$pf\Winy\Winy.exe" -Argument $arguments
    Register-ScheduledTask -TaskName 'test-as-system' -Action $act -User 'SYSTEM' -RunLevel Highest -Force | Out-Null
    Start-ScheduledTask 'test-as-system'
    $end = (Get-Date).AddMinutes(4)
    do { Start-Sleep 1; $state = (Get-ScheduledTask 'test-as-system').State } while ($state -eq 'Running' -and (Get-Date) -lt $end)
    Write-Host "> as SYSTEM: Winy.exe $arguments -> $((Get-ScheduledTaskInfo 'test-as-system').LastTaskResult)"
    Unregister-ScheduledTask 'test-as-system' -Confirm:$false
}
function Tasks { Get-ScheduledTask -TaskPath '\' | Where-Object { $_.TaskName -match '^(rs-|rtaskmgr)' } }
function Rights($name) { $s = New-Object -ComObject Schedule.Service; $s.Connect(); $s.GetFolder('\').GetTask($name).GetSecurityDescriptor(4) }
function Default-Value($key) { (Get-Item -LiteralPath $key -ErrorAction SilentlyContinue).GetValue('') }
function Target($lnk) { (New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath }
function From-Old { Get-Process | Where-Object { $_.Path -match '\\(rust-explorer|rust-settings|rust-shortcuts|rs-search|rtaskmgr)\\|\\rs-files\.exe|\.exe\.old' } }
$old_dirs = 'rust-explorer', 'rust-settings', 'rust-shortcuts', 'rs-search', 'rtaskmgr'
$pairs = @{
    'winy-explorer\winy-explorer.exe' = 'rust-explorer\rust-explorer.exe'; 'winy-explorer\winy-shell.exe' = 'rust-explorer\rs-shell.exe'
    'winy-files\winy-files.exe' = 'winy-files\rs-files.exe'; 'winy-settings\winy-settings.exe' = 'rust-settings\rust-settings.exe'
    'winy-settings\winy-wallpaper.exe' = 'rust-settings\rs-wallpaper.exe'; 'winy-shortcuts\winy-shortcuts.exe' = 'rust-shortcuts\rust-shortcuts.exe'
    'winy-search\winy-search.exe' = 'rs-search\rs.exe'; 'winy-search\winy-launcher.exe' = 'rs-search\rs-launcher.exe'
    'winy-taskmgr\winy-taskmgr.exe' = 'rtaskmgr\rtaskmgr-win32.exe'; 'winy-taskmgr\winy-cleaner.exe' = 'rtaskmgr\rs-du.exe'; 'winy-taskmgr\debloat.exe' = 'rtaskmgr\debloat.exe'
}
$ifeo = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe'
$verb = 'HKCU:\Software\Classes\Directory\shell\open\command'
$menu = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs"

Write-Host "== an install of $From"
$before = Join-Path $tmp 'before.exe'
Invoke-WebRequest "https://github.com/n0z0/winy/releases/download/$From/Winy.exe" -OutFile $before -UseBasicParsing
$null = Winy $before (@('install') + 'topbar', 'rust-search', 'rtaskmgr-win32', 'rust-settings', 'rust-shortcuts', 'rust-explorer-app', 'rust-explorer' + '--yes')
foreach ($o in $pairs.Values) { Check (Test-Path "$pf\$o") "before: $o" }
if ($bad.Count) { throw 'the old release did not install here: nothing to test' }
Get-ScheduledTask 'Winy-update' -ErrorAction SilentlyContinue | Disable-ScheduledTask | Out-Null # its hour could come up in the middle
$off = Tasks | Where-Object TaskName -like 'rs-search-*' | Select-Object -Last 1
if ($off) { $off | Disable-ScheduledTask | Out-Null; Write-Host "    switched off: $($off.TaskName), then $((Get-ScheduledTask $off.TaskName).State)" }
"1`tC:\a`tC:\.rs-du-quarantine\1\0_a" | Set-Content "$pf\rtaskmgr\quarantine-C.tsv"
$night = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
Set-ItemProperty $night 'WinyNightLight' "`"$pf\rust-settings\rust-settings.exe`" --nightlight"
Set-ItemProperty $night 'SomebodyElse' "`"$pf\rust-other\rust-settings.exe`""
$rights = @{}; Tasks | ForEach-Object { $rights[$_.TaskName] = Rights $_.TaskName }

Write-Host '== the update'
$home_ = "$pf\Winy"
Move-Item "$home_\Winy.exe" "$home_\Winy.exe.old" -Force
Copy-Item $new "$home_\Winy.exe"
$own = 'v' + ([regex]::Match((Get-Content "$root\Cargo.toml" -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value)
Set-Content "$home_\version.txt" $own -NoNewline
Remove-Item "$home_\plugins.txt" -ErrorAction SilentlyContinue
$running = @(From-Old).Count
As-System 'autoupdate apply'
foreach ($n in $pairs.Keys) {
    $src = if ($n -like 'winy-files\*') { 'winy-explorer.exe' } else { Split-Path -Leaf $n }
    Check ((Test-Path "$pf\$n") -and (Get-FileHash "$pf\$n").Hash -eq (Get-FileHash "$root\payload\$src").Hash) "arrived: $n"
    Check (Test-Path "$pf\$($pairs[$n])") "the old one stays for now: $($pairs[$n])"
}
Check ((Get-Content "$home_\plugins.txt" -ErrorAction SilentlyContinue) -eq $own) 'the update counts as done'
Check (@(From-Old).Count -ge $running) "programs on screen go on ($running)"
$tasks = @(Tasks)
Check ($tasks.Count -eq $rights.Count) "tasks: $($tasks.Count)"
foreach ($t in $tasks) {
    Check ($t.Actions[0].Execute -match '\\winy-[a-z]+\\winy-[a-z]+\.exe') "task $($t.TaskName): $($t.Actions[0].Execute) $($t.Actions[0].Arguments)"
    Check ((Rights $t.TaskName) -eq $rights[$t.TaskName]) "task $($t.TaskName): same rights"
}
if ($off) { $o = Get-ScheduledTask $off.TaskName; Check (-not $o.Settings.Enabled) "a task switched off stays off ($($o.TaskName): $($o.State), enabled $($o.Settings.Enabled))" }
Check ((Get-ItemProperty $ifeo).Debugger -eq "`"$pf\winy-taskmgr\winy-taskmgr.exe`"") 'Ctrl+Shift+Esc'
Check ((Default-Value $verb) -eq "`"$pf\winy-explorer\winy-explorer.exe`" `"%1`"") 'folders open in Winy Explorer'
Check ((Get-ItemProperty $night).WinyNightLight -eq "`"$pf\winy-settings\winy-settings.exe`" --nightlight") 'night light at sign-in'
Check ((Get-ItemProperty $night).SomebodyElse -eq "`"$pf\rust-other\rust-settings.exe`"") 'another program is left alone'
foreach ($l in @{ 'Winy Explorer' = 'winy-explorer\winy-explorer.exe'; 'Winy Settings' = 'winy-settings\winy-settings.exe'; 'Winy Shortcuts' = 'winy-shortcuts\winy-shortcuts.exe'; 'Task manager' = 'winy-taskmgr\winy-taskmgr.exe' }.GetEnumerator()) {
    Check ((Target "$menu\$($l.Key).lnk") -eq "$pf\$($l.Value)") "Start menu: $($l.Key)"
}

Write-Host '== while an old program runs, its folder stays'
"2`tC:\b`tC:\.rs-du-quarantine\2\0_b" | Add-Content "$pf\rtaskmgr\quarantine-C.tsv"
Set-Content "$home_\version.txt" 'v99.0.0' -NoNewline # newer than any release: the check that follows replaces nothing
if (From-Old) { As-System 'autoupdate'; Check (Test-Path "$pf\rust-explorer\rs-shell.exe") 'the old folder is still there' }

Write-Host '== after a sign-in nothing old runs'
Get-Process rs-shell, winy-shell -ErrorAction SilentlyContinue | Stop-Process -Force # first: it starts the others again
From-Old | Stop-Process -Force
Get-Process topbar, reshell -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep 2
From-Old | ForEach-Object { Write-Host "    still running: $($_.Path)" }
As-System 'autoupdate'
foreach ($d in $old_dirs) { Check (-not (Test-Path "$pf\$d")) "gone: $d" }
Check (-not (Test-Path "$pf\winy-files\rs-files.exe")) 'gone: rs-files.exe'
Check (@(Get-Content "$pf\winy-taskmgr\quarantine-C.tsv" | Where-Object { $_ }).Count -eq 2) 'the quarantine list came along, with the late line'

Write-Host '== the new programs run'
Tasks | Where-Object { $_.TaskName -like 'rs-search-*' -and $_.Settings.Enabled } | ForEach-Object { Stop-ScheduledTask $_.TaskName; Start-ScheduledTask $_.TaskName }
Start-ScheduledTask 'rs-overlay'
Start-Sleep 12
foreach ($n in 'winy-search', 'winy-shell') { Check (Get-Process $n -ErrorAction SilentlyContinue) "running: $n" }
Get-Process | Where-Object { $_.Path -like "$pf\*" -and $_.Path -match 'winy|topbar' } | ForEach-Object { Write-Host "    $($_.Path)" }

Write-Host '== removed'
$null = Winy "$home_\Winy.exe" 'rollback', '--yes'
foreach ($d in $old_dirs + 'winy-explorer', 'winy-settings', 'winy-shortcuts', 'winy-search', 'winy-files') { Check (-not (Test-Path "$pf\$d")) "gone: $d" }
Check (-not (Get-ItemProperty $ifeo -ErrorAction SilentlyContinue).Debugger) "Windows' own Task Manager is back"
Check (-not (Test-Path $verb) -or (Default-Value $verb) -notmatch 'winy|rust') 'folders open in Explorer'
Check (-not (Tasks)) 'no task is left'

Write-Host "== a new installer on an install of $From"
$null = Winy $before 'install', 'rust-settings', 'rust-shortcuts', '--yes'
$null = Winy $new 'uninstall', 'rust-shortcuts'
Check (-not (Test-Path "$pf\rust-shortcuts") -and -not (Test-Path "$pf\winy-shortcuts")) 'uninstall takes the old program with it'
$null = Winy $new 'update', 'rust-settings'
Check (Test-Path "$pf\winy-settings\winy-settings.exe") 'update brings the new name'
$null = Winy $new 'rollback', '--yes'
Check (-not (Test-Path "$pf\rust-settings") -and -not (Test-Path "$pf\winy-settings")) 'both are gone afterwards'

if ($bad.Count) { Write-Host "::error title=renamed::$(($bad | Select-Object -First 40) -join '%0A')%0A$(Install-Log 25)"; exit 1 }
Write-Host "::notice title=renamed::OK, $count checks"
