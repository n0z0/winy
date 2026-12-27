# Microsoft Edge goes and stays away, on a throwaway machine: only when another browser is there and opens the links, without the
# part that other programs need (WebView2), and so that all of it can be taken back. -Returned: Windows does not let a script
# choose the browser (Windows 11), so there it goes the way it goes when it has come back: by the hourly look.
param([switch]$Returned)
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=edge::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$(Install-Log 25)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
$x86 = ${env:ProgramFiles(x86)}
$edge = "$x86\Microsoft\Edge\Application\msedge.exe"
function WebView { [bool](Get-ChildItem "$x86\Microsoft\EdgeWebView\Application" -Recurse -Filter msedgewebview2.exe -ErrorAction SilentlyContinue) }
$dev, $state = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdateDev', 'HKLM:\SOFTWARE\Winy\edge'
function Value($key, $value) { (Get-ItemProperty $key -ErrorAction SilentlyContinue).$value }
if (-not (Test-Path $edge)) { throw 'Edge is not on this machine' }
$web = WebView; $devBefore = Test-Path $dev
if ((Winy $new 'install', 'wintools', '--yes') -ne 0) { throw $said }
$null = Winy "$home_\Winy.exe" 'autoupdate', 'off' # the hourly look would bring the released Winy

Write-Host '== what it needs first'
# Windows keeps the browser that was chosen under a hash, so here it is asked about as the machine has it
$choice = Value 'HKCU:\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice' 'ProgId'
$base = 'HKCU:\Software\Microsoft\Windows\Shell\Associations\UrlAssociations'
Write-Host "::notice title=browser choice::UserChoice=$choice, UserChoiceLatest=$(Value "$base\https\UserChoiceLatest\ProgId" 'ProgId') $(Value "$base\https\UserChoiceLatest" 'ProgId')"
Check ((Winy "$home_\Winy.exe" 'edge', 'off') -ne 0 -and $said -match 'links open in Edge') "refused while links open in Edge: $said"
Check ((Test-Path $edge) -and -not (Test-Path $state)) 'and nothing was changed'
$menu = 'HKLM:\SOFTWARE\Clients\StartMenuInternet'
$others = @(Get-ChildItem $menu | Where-Object { $_.PSChildName -notmatch '^(Microsoft Edge|IEXPLORE)' } | ForEach-Object PSChildName)
Check ($others.Count -gt 0) "other browsers: $($others -join ', ')"
$kept = 'HKLM:\SOFTWARE\kept-browsers'; New-Item $kept -Force | Out-Null
foreach ($o in $others) { Move-Item "$menu\$o" "$kept\$o" }
Check ((Winy "$home_\Winy.exe" 'edge', 'off') -ne 0 -and $said -match 'only browser') "refused as the only browser: $said"
foreach ($o in $others) { Move-Item "$kept\$o" "$menu\$o" }

Write-Host '== the updater of a PC'
# the machines of GitHub have no updater of Edge, a PC has one: the installer of Microsoft brings it
$get = "$tmp\MicrosoftEdgeSetup.exe"
Invoke-WebRequest 'https://go.microsoft.com/fwlink/?linkid=2108834&Channel=Stable&language=en' -OutFile $get -UseBasicParsing
$by = Get-AuthenticodeSignature $get
if ($by.Status -ne 'Valid' -or $by.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') { throw "not the installer of Microsoft: $($by.Status)" }
function Install-Edge {
    $p = Start-Process $get '/silent /install' -PassThru; $null = $p.Handle
    if (-not $p.WaitForExit(180000)) { return 'did not end in 3 minutes' }
    "exit 0x{0:x}" -f $p.ExitCode
}
$r = Install-Edge
$update = "$x86\Microsoft\EdgeUpdate\MicrosoftEdgeUpdate.exe"
Check ((Test-Path $update) -and (Test-Path $edge)) "Edge and its updater are here: $r"

Write-Host '== off'
Start-Process $edge 'about:blank'; Start-Sleep 4 # it may be open
if ($Returned) {
    New-Item $state -Force | Out-Null; Set-ItemProperty $state allow '-'; Set-ItemProperty $state allow32 '-'
    As-System 'autoupdate watch'
} else {
    foreach ($s in 'http', 'https') { New-Item "$base\$s\UserChoiceLatest\ProgId" -Force | Out-Null; Set-ItemProperty "$base\$s\UserChoiceLatest\ProgId" ProgId ChromeHTML }
    Check ((Winy "$home_\Winy.exe" 'edge', 'off') -eq 0) "removed: $said"
}
Check (-not (Test-Path $edge)) 'Edge is gone'
Check ((WebView) -eq $web) "WebView2 is as before: $web"

Write-Host '== its updater'
foreach ($a in '/c', '/browserreplacement', '/ua /installsource scheduler') { $p = Start-Process $update $a -PassThru; $null = $p.WaitForExit(30000) }
Start-Sleep 40
# measured, not demanded: the hourly look is there for the case that it does
Write-Host "::notice title=updater of Edge::brought it back by itself: $(Test-Path $edge)"

Write-Host '== it is back, however it came'
if (-not (Test-Path $edge)) { $r = Install-Edge }
Check (Test-Path $edge) "Edge is installed again: $r"
As-System 'autoupdate watch'
Check (-not (Test-Path $edge)) 'the hourly look removed it'
Check ((WebView) -eq $web -and (Test-Path $update)) 'WebView2 and its updater are still there'

Write-Host '== allowed again'
Check ((Winy "$home_\Winy.exe" 'edge', 'back') -eq 0) $said
Check ((Test-Path $dev) -eq $devBefore -and -not (Test-Path $state)) 'the registry is as before'
$r = Install-Edge
As-System 'autoupdate watch'
Check (Test-Path $edge) "Edge can be installed, and stays: $r"
Finish 'removing Edge'
