# A security program that guards the place where a program of Windows is replaced, on a throwaway machine: the components are
# installed all the same, what was not possible is said, and everything goes again.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=guarded::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 25)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
$ifeo = 'SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options'
function Debugger($name) { (Get-ItemProperty "HKLM:\$ifeo\$name" -ErrorAction SilentlyContinue).Debugger }
# nobody may write there, as when an antivirus says no
function Guard($name, [bool]$on) {
    $k = [Microsoft.Win32.Registry]::LocalMachine.CreateSubKey("$ifeo\$name", 'ReadWriteSubTree', 'None')
    $k = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey("$ifeo\$name", 'ReadWriteSubTree', 'ChangePermissions, ReadPermissions')
    $acl = $k.GetAccessControl('Access')
    $rule = New-Object Security.AccessControl.RegistryAccessRule((New-Object Security.Principal.SecurityIdentifier 'S-1-1-0'), 'SetValue', 'Deny')
    if ($on) { $acl.AddAccessRule($rule) } else { $null = $acl.RemoveAccessRule($rule) }
    $k.SetAccessControl($acl); $k.Close()
}
'notepad.exe', 'SearchHost.exe' | ForEach-Object { Guard $_ $true }
Check ((Winy $new 'install', 'wintools', '--yes') -eq 0) "Notepad, Calculator and the others are installed: $said"
Check (Test-Path "$pf\wintools\wintools.exe") 'the program is there'
Check (-not (Debugger notepad.exe)) 'notepad.exe of Windows was not replaced'
Check ("$(Debugger calc.exe)" -match 'wintools') "calc.exe was: $(Debugger calc.exe)"
Check ((Install-Log 25) -match 'notepad\.exe of Windows is not replaced') 'the log says which one'
Check ((Winy $new 'install', 'rust-search', '--yes') -eq 0) "file search is installed: $said"
Check ((Test-Path "$pf\winy-search\winy-search.exe") -and -not (Debugger SearchHost.exe)) 'next to the search of Windows'
Check ((Install-Log 25) -match 'Windows Search stays on') 'the log says so'
'notepad.exe', 'SearchHost.exe' | ForEach-Object { Guard $_ $false }
foreach ($n in 'wintools', 'rust-search') { Check ((Winy $new 'update', $n, '--yes') -eq 0) "$n again, when nothing guards it: $said" }
Check ("$(Debugger notepad.exe)" -match 'wintools') "now notepad.exe is replaced: $(Debugger notepad.exe)"
Check ((Winy $new 'uninstall', 'rust-search', 'wintools', '--yes') -eq 0) "both are removed: $said"
Check (-not (Debugger notepad.exe) -and -not (Debugger calc.exe) -and -not (Debugger SearchHost.exe)) 'nothing of Windows is replaced any more'
Finish 'a guarded PC'
