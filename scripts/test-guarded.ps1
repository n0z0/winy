# A security program that guards the place where a program of Windows is replaced, on a throwaway machine: the components are
# installed all the same, what was not possible is said, and everything goes again.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=guarded::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 25)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
$ifeo = 'SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options'
function Debugger($name) { (Get-ItemProperty "HKLM:\$ifeo\$name" -ErrorAction SilentlyContinue).Debugger }
function Links { $sh = New-Object -ComObject WScript.Shell; @(Get-ChildItem "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\*.lnk" | Where-Object { $sh.CreateShortcut($_.FullName).TargetPath -eq "$pf\wintools\wintools.exe" }).Count }
# nobody may write there, as when an antivirus says no
function Guard($name, [bool]$on) {
    if ($on) { [Microsoft.Win32.Registry]::LocalMachine.CreateSubKey("$ifeo\$name").Close() } # taking the rule away: the key is there, and refuses this
    $k = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey("$ifeo\$name", 'ReadWriteSubTree', 'ChangePermissions, ReadPermissions')
    $acl = $k.GetAccessControl('Access')
    $rule = New-Object Security.AccessControl.RegistryAccessRule((New-Object Security.Principal.SecurityIdentifier 'S-1-1-0'), 'SetValue', 'Deny')
    if ($on) { $acl.AddAccessRule($rule) } else { $null = $acl.RemoveAccessRule($rule) }
    $k.SetAccessControl($acl); $k.Close()
}
'calc.exe', 'SearchHost.exe' | ForEach-Object { Guard $_ $true } # the two that one PC refused, while it allowed notepad.exe
Check ((Winy $new 'install', 'wintools', '--yes') -eq 0) "Notepad, Calculator and the others are installed: $said"
Check (Test-Path "$pf\wintools\wintools.exe") 'the program is there'
Check ((Links) -eq 12) "shortcuts in the Start menu: $(Links)"
Check (((Get-Item 'HKLM:\SOFTWARE\Classes\.json\OpenWithProgids').Property -contains 'WinyText') -and (Get-ItemProperty 'HKLM:\SOFTWARE\RegisteredApplications').'Winy PDF') 'the programs are offered under Open with'
Check (-not (Debugger calc.exe)) 'calc.exe of Windows was not replaced'
Check ("$(Debugger notepad.exe)" -match 'wintools') "notepad.exe was: $(Debugger notepad.exe)"
Check ((Install-Log 25) -match 'calc\.exe of Windows is not replaced') 'the log says which one'
Check ((Winy $new 'install', 'rust-search', '--yes') -eq 0) "file search is installed: $said"
Check ((Test-Path "$pf\winy-search\winy-search.exe") -and -not (Debugger SearchHost.exe)) 'next to the search of Windows'
Check ((Install-Log 25) -match 'the search window of Windows stays') 'the log says so'
$service = Get-Service WSearch -ErrorAction SilentlyContinue
Check (-not $service -or $service.StartType -eq 'Disabled') "the indexing service of Windows is off: $($service.StartType)"
'calc.exe', 'SearchHost.exe' | ForEach-Object { Guard $_ $false }
foreach ($n in 'wintools', 'rust-search') { Check ((Winy $new 'update', $n, '--yes') -eq 0) "$n again, when nothing guards it: $said" }
Check (("$(Debugger calc.exe)" -match 'wintools') -and (Debugger SearchHost.exe)) "now both are replaced: $(Debugger calc.exe), $(Debugger SearchHost.exe)"
foreach ($n in 'rust-search', 'wintools') { Check ((Winy $new 'uninstall', $n, '--yes') -eq 0) "$n is removed: $said" }
Check (-not (Debugger notepad.exe) -and -not (Debugger calc.exe) -and -not (Debugger SearchHost.exe)) 'nothing of Windows is replaced any more'
Check ((Links) -eq 0) "shortcuts that stay behind: $(Links)"
Check (-not ((Get-Item 'HKLM:\SOFTWARE\Classes\.json\OpenWithProgids' -ErrorAction SilentlyContinue).Property -contains 'WinyText')) 'nor is anything offered under Open with'
$log = @(Get-Content "$env:ProgramData\plugin-launcher\install.log" -Encoding UTF8)
Check (@($log | Where-Object { $_ -notmatch '^\[\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\] \S' }).Count -eq 0) "every line of the log has its time: $(($log | Select-Object -First 3) -join ' / ')"
Check ([bool]($log -match '\] == Winy v[\d.]+, Windows \d+, antivirus: \S')) 'it begins with the versions and the antivirus'
Check (-not ($log -match 'CategoryInfo|At line:')) 'no pieces of scripts in it'
Write-Host '== shortcuts of the other programs'
$start = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs"; $clock = [Diagnostics.Stopwatch]::StartNew()
Check ((Winy $new 'install', 'rust-settings', 'rtaskmgr-win32', '--yes') -eq 0) "Settings and Task Manager are installed: $said"
$sh = New-Object -ComObject WScript.Shell
$to = @(Get-ChildItem "$start\*.lnk" | ForEach-Object { $l = $sh.CreateShortcut($_.FullName); "$($l.TargetPath) $($l.Arguments)".Trim() })
foreach ($want in "$pf\winy-settings\winy-settings.exe", "$pf\Winy\Winy.exe") { Check ($to -contains $want) "a shortcut to ${want}: $($to -join ' | ')" }
Check ([bool]($to -match 'winy-taskmgr\.exe')) 'and to Task Manager'
Write-Host "    $([int]$clock.Elapsed.TotalSeconds) s"
Finish 'a guarded PC'
