# Microsoft Edge goes and stays away, on a throwaway machine: only when another browser is there and opens the links, without the
# part that other programs need (WebView2), and so that all of it can be taken back. -Upgrade: it came with an upgrade of Windows.
param([switch]$Upgrade)
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=edge::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$(Install-Log 25)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
$x86 = ${env:ProgramFiles(x86)}
$edge = "$x86\Microsoft\Edge\Application\msedge.exe"
function WebView { [bool](Get-ChildItem "$x86\Microsoft\EdgeWebView\Application" -Recurse -Filter msedgewebview2.exe -ErrorAction SilentlyContinue) }
$dev, $rule, $state = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdateDev', 'HKLM:\SOFTWARE\Policies\Microsoft\EdgeUpdate', 'HKLM:\SOFTWARE\Winy\edge'
$name = 'Install{56EB18F8-B008-4CBD-B6D2-8C97FE7E9062}'
function Value($key, $value) { (Get-ItemProperty $key -ErrorAction SilentlyContinue).$value }
if (-not (Test-Path $edge)) { throw 'Edge is not on this machine' }
$web = WebView; $devBefore = Test-Path $dev; $ruleBefore = Value $rule $name
if ((Winy $new 'install', 'wintools', '--yes') -ne 0) { throw $said }
$null = Winy "$home_\Winy.exe" 'autoupdate', 'off' # the hourly look would bring the released Winy

Write-Host '== what it needs first'
# Windows keeps the browser that was chosen under a hash, so here it is asked about as the machine has it
$choice = Value 'HKCU:\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice' 'ProgId'
Write-Host "    links open in: $choice"
Check ((Winy "$home_\Winy.exe" 'edge', 'off') -ne 0 -and $said -match 'links open in Edge') "refused while links open in Edge: $said"
Check ((Test-Path $edge) -and -not (Test-Path $state)) 'and nothing was changed'
$menu = 'HKLM:\SOFTWARE\Clients\StartMenuInternet'
$others = @(Get-ChildItem $menu | Where-Object { $_.PSChildName -notmatch '^(Microsoft Edge|IEXPLORE)' } | ForEach-Object PSChildName)
Check ($others.Count -gt 0) "other browsers: $($others -join ', ')"
$kept = 'HKLM:\SOFTWARE\kept-browsers'; New-Item $kept -Force | Out-Null
foreach ($o in $others) { Move-Item "$menu\$o" "$kept\$o" }
Check ((Winy "$home_\Winy.exe" 'edge', 'off') -ne 0 -and $said -match 'only browser') "refused as the only browser: $said"
foreach ($o in $others) { Move-Item "$kept\$o" "$menu\$o" }

Write-Host '== off'
# the choice of the person, written as newer builds of Windows also keep it: Winy reads this one first
$latest = 'HKCU:\Software\Microsoft\Windows\Shell\Associations\UrlAssociations'
foreach ($s in 'http', 'https') { New-Item "$latest\$s\UserChoiceLatest\ProgId" -Force | Out-Null; Set-ItemProperty "$latest\$s\UserChoiceLatest\ProgId" ProgId ChromeHTML }
Start-Process $edge 'about:blank'; Start-Sleep 4 # it may be open
if ($Upgrade) {
    New-Item $state -Force | Out-Null; Set-ItemProperty $state allow '-'; Set-ItemProperty $state rule '-'; Set-ItemProperty $state build '19045'
    $null = Winy "$home_\Winy.exe" 'autoupdate', 'watch'
    Check ((Value $state 'build') -ne '19045') 'it came with an upgrade: the hourly look removes it again'
} else {
    Check ((Winy "$home_\Winy.exe" 'edge', 'off') -eq 0) "removed: $said"
}
Check (-not (Test-Path $edge)) 'Edge is gone'
Check ((WebView) -eq $web) "WebView2 is as before: $web"
Check ((Value $rule $name) -eq 0) 'its updater may not install it'

Write-Host '== it stays away'
# the machines of GitHub have no updater of Edge, a PC has one: the installer of Microsoft brings it, and asks the same rule as the updater
$get = "$tmp\MicrosoftEdgeSetup.exe"
Invoke-WebRequest 'https://go.microsoft.com/fwlink/?linkid=2108834&Channel=Stable&language=en' -OutFile $get -UseBasicParsing
$by = Get-AuthenticodeSignature $get
if ($by.Status -ne 'Valid' -or $by.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') { throw "not the installer of Microsoft: $($by.Status)" }
function Install-Edge($seconds) {
    $p = Start-Process $get '/silent /install' -PassThru; $null = $p.Handle
    $t = [Diagnostics.Stopwatch]::StartNew()
    while (-not (Test-Path $edge) -and $t.Elapsed.TotalSeconds -lt $seconds -and -not ($p.HasExited -and $t.Elapsed.TotalSeconds -gt 20)) { Start-Sleep 1 }
    if (-not $p.HasExited) { $null = $p.WaitForExit(20000) }
    "exit $(if ($p.HasExited) { '0x{0:x}' -f $p.ExitCode } else { 'none' }) after $([int]$t.Elapsed.TotalSeconds) s"
}
$r = Install-Edge 90
Check (-not (Test-Path $edge)) "the installer of Microsoft is held back: $r"
$update = "$x86\Microsoft\EdgeUpdate\MicrosoftEdgeUpdate.exe"; $there = Test-Path $update
if ($there) {
    foreach ($a in '/browserreplacement', '/ua /installsource scheduler') { $p = Start-Process $update $a -PassThru; $null = $p.WaitForExit(30000) }
    Start-Sleep 20
}
Check (-not (Test-Path $edge)) "and so is its updater (on this machine: $there)"
Check ((WebView) -eq $web) 'WebView2 is still there'

Write-Host '== an upgrade of Windows, and a person who installs it'
function Fake-Edge { New-Item -ItemType Directory (Split-Path $edge) -Force | Out-Null; Set-Content $edge 'x' }
Fake-Edge
$null = Winy "$home_\Winy.exe" 'autoupdate', 'watch'
Check ((Test-Path $edge) -and -not (Test-Path $state) -and $null -eq (Value $rule $name)) 'installed by hand: it stays, and the rule goes'
Remove-Item $edge

Write-Host '== back'
Check ((Winy "$home_\Winy.exe" 'edge', 'off') -eq 0 -and (Value $rule $name) -eq 0) "kept away again: $said"
Check ((Winy "$home_\Winy.exe" 'edge', 'back') -eq 0) $said
Check ((Value $rule $name) -eq $ruleBefore -and (Test-Path $dev) -eq $devBefore -and -not (Test-Path $state)) 'the registry is as before'
$r = Install-Edge 150
Check (Test-Path $edge) "and Edge can be installed again: $r"
Finish 'removing Edge'
