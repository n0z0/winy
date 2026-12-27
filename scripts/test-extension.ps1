# Office documents in Edge and Chrome: Winy's extension, the program that answers it and the installed Winy, in the real browsers.
# For a machine that is thrown away (CI): it installs Winy.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=extension::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$(Install-Log 25)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
$o = 'C:\Kantor'; $doc = "$o\2026\laporan.pdf"
New-Item -ItemType Directory "$o\2026" -Force | Out-Null
$bytes = New-Object byte[] 300000; (New-Object Random 7).NextBytes($bytes); [IO.File]::WriteAllBytes($doc, $bytes)

Write-Host '== set up'
if ((Winy $new 'install', 'topbar', '--yes') -ne 0) { throw $said }
$office = "$pf\topbar\winy-office.exe"
Check (Test-Path $office) 'the program that answers is installed'
if ((Winy "$home_\Winy.exe" 'lend', 'on', "`"$o`"") -ne 0) { throw $said }
if ((Winy "$home_\Winy.exe" 'lend', 'sites', 'kantor.test') -ne 0) { throw $said }

$key = 'HKLM:\SOFTWARE\Google\Chrome\NativeMessagingHosts\id.co.if.n0z0.winy'
$file = (Get-ItemProperty $key -ErrorAction SilentlyContinue).'(default)'
$told = if ($file -and (Test-Path $file)) { Get-Content $file -Raw | ConvertFrom-Json }
Check ($told.path -eq $office -and $told.allowed_origins.Count -ge 1) "Chrome is told who answers the extension of its store: $($told.allowed_origins)"

Write-Host '== the browsers, both at once'
$jobs = @(
    @('Chrome', "$env:ProgramFiles\Google\Chrome\Application\chrome.exe", 8123),
    @('Edge', "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe", 8124)
) | ForEach-Object {
    if (-not (Test-Path $_[1])) { Check $false "$($_[0]) is not on this machine"; return }
    Start-Job -Name $_[0] -ArgumentList "$PSScriptRoot\test-extension.mjs", $_[0], $_[1], $office, $doc, "C:\own-$($_[0])", $_[2] {
        param($script, $name, $exe, $office, $doc, $own, $port)
        & node $script $name $exe $office $doc $own $port 2>&1 | ForEach-Object { "$_" }
        "exit $LASTEXITCODE"
    }
}
foreach ($j in $jobs) {
    $out = @(Receive-Job $j -Wait)
    $out | ForEach-Object { Write-Host "    $_" }
    $wrong = @($out -match 'WRONG')
    Check ($out[-1] -eq 'exit 0') "$($j.Name): $(if ($wrong) { $wrong -join ' // ' } else { "$(@($out -match '^  ok').Count) checks" })"
}

Write-Host '== off'
Check ((Winy "$home_\Winy.exe" 'lend', 'off') -eq 0) "lending is over: $said"
Check (-not (Test-Path $key) -and -not (Test-Path $file)) 'and Chrome is as before'
Finish 'the extension for Edge and Chrome'
