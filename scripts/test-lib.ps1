# What the tests on a throwaway machine share (build.yml, job machine). Each of them reports an error by itself: the
# log is only for those who sign in to GitHub, an annotation is for everyone.
if (-not $env:GITHUB_ACTIONS) { throw 'only for the test machines of GitHub Actions: this changes the system' }
$root = Split-Path $PSScriptRoot
$pf = $env:ProgramFiles
$tmp = Join-Path $env:RUNNER_TEMP 'winy-test'
New-Item -ItemType Directory -Force $tmp | Out-Null
$new = "$root\target\release\plugin-launcher.exe"
$count = 0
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
    $script:said = @(Get-Content $log -Encoding UTF8 -ErrorAction SilentlyContinue) -join ' '; Write-Host "    $said"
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
$home_ = "$pf\Winy"
$own = 'v' + ([regex]::Match((Get-Content "$root\Cargo.toml" -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value)
# puts another Winy.exe in the place of the installed one, as an update does before it lets the new one go on
function Swap-Winy($exe, $version) {
    Move-Item "$home_\Winy.exe" "$home_\Winy.exe.old$(Get-Random)" -Force
    Copy-Item $exe "$home_\Winy.exe"
    Set-Content "$home_\version.txt" $version -NoNewline
    Remove-Item "$home_\plugins.txt" -ErrorAction SilentlyContinue
}
$releases = 'https://github.com/n0z0/winy/releases'
function Latest-Release {
    Invoke-WebRequest "$releases/latest/download/manifest.txt" -OutFile "$tmp\latest.txt" -UseBasicParsing
    [regex]::Match([IO.File]::ReadAllText("$tmp\latest.txt"), '(?m)^version (v[\d.]+)').Groups[1].Value
}
# whether the programs of that release have the names winy-...: its source says so, not its number
function Has-New-Names($version) {
    cmd /c "git -C `"$root`" fetch -q --depth 1 origin tag $version 2>&1" | Write-Host
    if ($LASTEXITCODE) { throw "the source of $version could not be fetched" }
    cmd /c "git -C `"$root`" cat-file -e ${version}:src/install/moved.rs 2>nul"
    $LASTEXITCODE -eq 0
}
function Finish($title) {
    if ($bad.Count) { Write-Host "::error title=$title::$(($bad | Select-Object -First 40) -join '%0A')%0A$(Install-Log 25)"; exit 1 }
    Write-Host "::notice title=$title::OK, $count checks"
}
