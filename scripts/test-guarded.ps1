# A security program that guards the place where a program of Windows is replaced, on a throwaway machine: the components are
# installed all the same, what was not possible is said, and everything goes again.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=guarded::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 25)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
$ifeo = 'SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options'
function Debugger($name) { (Get-ItemProperty "HKLM:\$ifeo\$name" -ErrorAction SilentlyContinue).Debugger }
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
Finish 'a guarded PC'
