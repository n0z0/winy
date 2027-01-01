$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=exclusions::$_ (line $($_.InvocationInfo.ScriptLineNumber))"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
if ((Winy $new 'install', 'rust-settings', '--yes') -ne 0) { throw $said }
$settings = "$pf\winy-settings\winy-settings.exe"
function Sec([string[]]$a) { $p = Start-Process $settings -ArgumentList (@('--sec') + $a) -PassThru -Wait; $p.ExitCode }
$keys = @{ process = 'HKLM:\SOFTWARE\Microsoft\Windows Defender\Exclusions\Processes'; path = 'HKLM:\SOFTWARE\Microsoft\Windows Defender\Exclusions\Paths' }
function Listed($kind, $name) { $k = Get-Item $keys[$kind] -ErrorAction SilentlyContinue; [bool]($k -and $k.GetValueNames() -contains $name) }
function Shown($kind, $name) { $p = Get-MpPreference; @($(if ($kind -eq 'path') { $p.ExclusionPath } else { $p.ExclusionProcess })) -contains $name }
# how long after the program ended the list is as wanted: 0 is at once
function Later($kind, $name, $want) { $t = [Diagnostics.Stopwatch]::StartNew(); while ((Listed $kind $name) -ne $want -and $t.Elapsed.TotalSeconds -lt 60) { Start-Sleep -Milliseconds 50 }; if ((Listed $kind $name) -ne $want) { -1 } else { $t.ElapsedMilliseconds } }
$load = [int]$env:LOAD
$busy = @(); if ($load) { $busy = 1..$load | ForEach-Object { Start-Process powershell -WindowStyle Hidden -PassThru -ArgumentList '-NoProfile', '-Command', 'while ($true) { Get-ChildItem C:\Windows\System32 -Filter *.dll | Select-Object -First 400 | ForEach-Object { $null = [IO.File]::ReadAllBytes($_.FullName) } }' } }
Start-Sleep 2; $out = [Collections.Generic.List[string]]::new(); $all = [Diagnostics.Stopwatch]::StartNew(); $n = 0
while ($n -lt 12 -and $all.Elapsed.TotalMinutes -lt 11) {
    $n++; $say = @()
    Add-MpPreference -ExclusionProcess 'powershell.exe'; $first = Later 'process' 'powershell.exe' $true
    $t = [Diagnostics.Stopwatch]::StartNew(); $code = Sec 'excl-rm', 'process', 'powershell.exe'; $ms = $t.ElapsedMilliseconds; $after = Later 'process' 'powershell.exe' $false
    $say += "set by Windows, listed after $first; Winy took it out: exit $code in $ms ms, gone $after ms later, still shown $(Shown 'process' 'powershell.exe')"
    $f = "C:\winy-folder-$n"; $t.Restart(); $code2 = Sec 'excl-add', $f; $ms = $t.ElapsedMilliseconds; $after = Later 'path' $f $true
    $say += "added a folder: exit $code2 in $ms ms, listed $after ms later, shown $(Shown 'path' $f)"
    $t.Restart(); $code3 = Sec 'excl-rm', 'path', $f; $ms = $t.ElapsedMilliseconds; $after = Later 'path' $f $false
    $say += "took it out: exit $code3 in $ms ms, gone $after ms later"
    $out.Add("$n $(if ($code -or $code2 -or $code3) { 'BAD' } else { 'good' }) $($say -join ' ## ')"); Write-Host $out[$out.Count - 1]
}
$busy | Stop-Process -Force -ErrorAction SilentlyContinue
$s = Get-MpComputerStatus
Write-Host "::notice title=exclusions with load $load::running $($s.AMRunningMode), real time $($s.RealTimeProtectionEnabled), tamper $($s.IsTamperProtected)%0A$($out -join '%0A')"
