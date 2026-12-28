# A PC on which the installed Winy cannot reach GitHub, on a throwaway machine: the command of the site brings it up to date
# all the same, also while its window is open. The release is one of this build, served from here.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=stuck::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 25)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
$exe, $tools = "$home_\Winy.exe", "$pf\wintools\wintools.exe"
function Same($a, $b) { (Get-FileHash $a).Hash -eq (Get-FileHash $b).Hash }
function Marker($name) { "$(Get-Content "$home_\$name" -ErrorAction SilentlyContinue)".Trim() }
# another file that still runs: something is written behind the program
function Alter($file) { $f = [IO.File]::Open($file, 'Append'); $f.WriteByte(0); $f.Close() }

Check ((Winy $new 'install', 'wintools', '--yes') -eq 0) "installed: $said"
Get-ScheduledTask 'Winy-update' | Disable-ScheduledTask | Out-Null # its hour could come up in the middle
Get-Process wintools, Winy -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
Alter $exe; Alter $tools
'version.txt', 'plugins.txt' | ForEach-Object { Set-Content "$home_\$_" 'v0.8.1' -NoNewline }
New-NetFirewallRule -DisplayName 'test: curl' -Direction Outbound -Action Block -Program "$env:SystemRoot\System32\curl.exe" | Out-Null
Set-NetFirewallProfile -All -Enabled True

$site = Join-Path $tmp 'site'; $release = "$site\download\$own"; $latest = "$site\latest\download"
New-Item -ItemType Directory -Force $release, $latest | Out-Null
Copy-Item $new "$release\Winy.exe"
$manifest = "winy-manifest 1`nversion $own`n$((Get-FileHash $new).Hash.ToLower()) Winy.exe`n"
foreach ($d in $release, $latest) { [IO.File]::WriteAllText("$d\manifest.txt", $manifest); [IO.File]::WriteAllText("$d\manifest.sig", '00' * 64) }
$port = Get-Random -Minimum 20000 -Maximum 40000
$server = Start-Process python -ArgumentList '-m', 'http.server', $port, '--bind', '127.0.0.1', '--directory', "`"$site`"" -PassThru -WindowStyle Hidden
# nobody but the owner can sign: the copy for this test takes any signature (test-install.ps1 looks at the real check)
$text = [IO.File]::ReadAllText("$root\install.ps1"); $was = $text.Length
$text = $text.Replace("'https://github.com/n0z0/winy/releases'", "'http://127.0.0.1:$port'"); if ($text.Length -eq $was) { throw 'the address was not found in install.ps1' }
$was = $text.Length
$text = $text.Replace('if ($signature.Length -ne 64 -or $key.Length -ne 32) { return $false }', 'return $true'); if ($text.Length -eq $was) { throw 'the check was not found in install.ps1' }
$text = $text.Replace("'https://n0z0.if.co.id/winy/release'", "'http://127.0.0.1:$port/none'")
$copy = "$tmp\install.ps1"; [IO.File]::WriteAllText($copy, $text)
for ($i = 0; $i -lt 40; $i++) { try { $null = Invoke-WebRequest "http://127.0.0.1:$port/" -UseBasicParsing; break } catch { Start-Sleep -Milliseconds 250 } }

try {
    Write-Host '== by itself'
    $code = Winy $exe 'autoupdate', 'approved', $own
    Check ($code -ne 0 -and (Marker version.txt) -eq 'v0.8.1') "the installed one cannot: $code, $(Marker version.txt), $said"
    Write-Host '== with the command of the site'
    $window = Start-Process $exe -PassThru; Start-Sleep 5
    $said = & $copy -KeepTelemetry -Restart *>&1 | Out-String; Write-Host $said
    Check ($said -match 'Downloading it here') 'it says that it downloads by itself'
    Check ($said -match "Winy $([regex]::Escape($own)) is installed") 'and that it is done'
    Check ((Marker version.txt) -eq $own -and (Marker plugins.txt) -eq $own) "versions: $(Marker version.txt), $(Marker plugins.txt)"
    Check (Same $exe $new) 'Winy.exe is the new one'
    Check (Same $tools "$root\payload\wintools.exe") 'and so are the programs'
    Check (-not (Test-Path "$pf\topbar\topbar.exe")) 'nothing else was installed'
    Check ([bool](Get-ScheduledTask 'Winy-update' -ErrorAction SilentlyContinue)) 'the hourly check is there'
    Check (-not $window.HasExited) 'the window that was open stays'
    Write-Host '== never back'
    'version.txt', 'plugins.txt' | ForEach-Object { Set-Content "$home_\$_" 'v99.0.0' -NoNewline }
    Check ((Winy $new 'autoupdate', 'take') -ne 0 -and (Marker version.txt) -eq 'v99.0.0') "an older copy is refused: $said"
} finally {
    Stop-Process $server -Force -ErrorAction SilentlyContinue
    Remove-NetFirewallRule -DisplayName 'test: curl' -ErrorAction SilentlyContinue
}
Finish 'stuck'
