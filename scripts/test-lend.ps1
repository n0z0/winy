# Lending the PC, on a throwaway machine: the account that Winy makes reads everything except the office folders, also what was
# moved into them later, and afterwards every permission is as it was.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=lend::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$(Install-Log 25)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
$drive = if (Test-Path D:\) { 'D:' } else { 'C:' }
$o, $x, $io = "$drive\Dokumen Kantor", "$drive\Lain", 'C:\lend-test'
New-Item -ItemType Directory "$o\sub\deep", $x, $io -Force | Out-Null
function Put($p) { Set-Content -LiteralPath $p 'text' }
$long = "$o\" + ('a' * 100) + '\' + ('b' * 100); [void][IO.Directory]::CreateDirectory("\\?\$long"); [IO.File]::WriteAllText("\\?\$long\" + ('c' * 60) + '.txt', 'text')
'plain.txt', 'sub\deep\below.txt', 'granted.txt', 'alone.txt' | ForEach-Object { Put "$o\$_" }
'moved.txt', 'moved-later.txt', 'copied.txt', 'private.txt' | ForEach-Object { Put "$x\$_" }
icacls "$o\granted.txt" /grant '*S-1-1-0:R' | Out-Null
icacls "$o\alone.txt" /inheritance:d | Out-Null
cmd /c mklink /J "$o\link" $x | Out-Null
Move-Item "$x\moved.txt" $o
# without the mark that Windows itself has passed the entries on (AI): it gives nobody a right
function Permissions {
    foreach ($f in Get-ChildItem -LiteralPath $o -Recurse | Where-Object { $_.FullName -notmatch '\\link' }) {
        $sddl = [string](Get-Acl -LiteralPath $f.FullName -ErrorAction SilentlyContinue).Sddl
        $f.Name + ' ' + $sddl.Replace('D:AI(', 'D:(').Replace('D:PAI(', 'D:P(')
    }
}
$before = Permissions

Write-Host '== what cannot be an office folder'
foreach ($no in "$drive\", 'C:\Windows', 'C:\Users', "$drive\not there", 'relative') { Check ((Winy $new 'lend', 'on', "`"$no`"") -ne 0) "refused: $no" }
Check (-not (Get-LocalUser Pinjam -ErrorAction SilentlyContinue)) 'and no account was made'

Write-Host '== on'
if ((Winy $new 'lend', 'on', "`"$o`"") -ne 0) { throw $said }
Check $true "the PC can be lent: $($said -replace 'it is .*', 'it is ...')"
$user = Get-LocalUser Pinjam
Check $user.Enabled 'the account is there'
Check (-not (Get-LocalGroupMember -SID S-1-5-32-544 | Where-Object { $_.SID -eq $user.SID })) 'it is no administrator'
Check ([bool](Get-LocalGroupMember -SID S-1-5-32-545 | Where-Object { $_.SID -eq $user.SID })) 'it is an ordinary user'
icacls $io /grant "*$($user.SID):(OI)(CI)F" | Out-Null
$pw = 'T3st-' + [guid]::NewGuid().ToString('N').Substring(0, 14) # only so that this test can start a program as that account
Set-LocalUser Pinjam -Password (ConvertTo-SecureString $pw -AsPlainText -Force)
$cred = New-Object pscredential "$env:COMPUTERNAME\Pinjam", (ConvertTo-SecureString $pw -AsPlainText -Force)
@'
$out = @(foreach ($f in Get-Content C:\lend-test\files.txt) { try { [void][IO.File]::ReadAllText($f); "READ $f" } catch { "no $f" } })
try { $n = @([IO.Directory]::GetFileSystemEntries((Get-Content C:\lend-test\folder.txt))).Count; $out += "READ list $n" } catch { $out += 'no list' }
$own = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'own.txt'
try { Set-Content $own 'x' -ErrorAction Stop; $out += "READ $own" } catch { $out += "no $own" }
Set-Content C:\lend-test\answer.txt $out -Encoding UTF8
'@ | Set-Content "$io\read.ps1"
Set-Content "$io\folder.txt" $o -Encoding UTF8
function As-Borrower([string[]]$files) {
    Set-Content "$io\files.txt" $files -Encoding UTF8; Remove-Item "$io\answer.txt" -ErrorAction SilentlyContinue
    Start-Process powershell.exe -Credential $cred -LoadUserProfile -WorkingDirectory C:\ -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File $io\read.ps1" -Wait -WindowStyle Hidden
    @(Get-Content "$io\answer.txt" -Encoding UTF8)
}
$office = @('plain.txt', 'sub\deep\below.txt', 'granted.txt', 'alone.txt', 'moved.txt' | ForEach-Object { "$o\$_" }) + ("\\?\$long\" + ('c' * 60) + '.txt')
$a = As-Borrower ($office + "$x\private.txt")
Check (@($a -match '^no ').Count -eq $office.Count + 1) "office files stay closed: $(($a -match '^READ') -join ', ')"
Check ($a -contains "READ $x\private.txt") 'other files can be read'
Check ([bool]($a -match '^READ .*own\.txt')) 'it has documents of its own'
Check ((Get-Content "$o\plain.txt") -eq 'text') 'the owner reads them as before'

Write-Host '== files that come later'
Copy-Item "$x\copied.txt" $o; Put "$o\new.txt"; Move-Item "$x\moved-later.txt" $o
$later = 'copied.txt', 'new.txt', 'moved-later.txt' | ForEach-Object { "$o\$_" }
Write-Host "    before the sweep: $((As-Borrower $later) -join ', ')"
Check ((Winy $new 'lend', 'check') -eq 0) "the sweep before handing over: $said"
$a = As-Borrower $later
Check (@($a -match '^no ').Count -eq 4) "closed after it: $($a -join ', ')"
$t = [Diagnostics.Stopwatch]::StartNew(); $null = New-Item -ItemType Directory "$o\many"
1..5000 | ForEach-Object { [IO.File]::WriteAllText("$o\many\$_.txt", '') }; $t.Restart()
Check ((Winy $new 'lend', 'check') -eq 0 -and $t.Elapsed.TotalSeconds -lt 15) "5000 more files: $([int]$t.ElapsedMilliseconds) ms"
Remove-Item "$o\many" -Recurse

Write-Host '== handing over'
# the button that leads back lies next to the bar, which is not installed here
New-Item -ItemType Directory "$pf\topbar" -Force | Out-Null; Copy-Item "$root\payload\winy-office.exe" "$pf\topbar\"
Check ((Winy $new 'lend', 'on', "`"$o`"") -eq 0) "set up again, now with the button: $said"
$b = Get-ScheduledTask 'Winy-lend-back' -ErrorAction SilentlyContinue
Check ($b -and $b.Principal.UserId -match 'Pinjam|S-1-5-21-' -and $b.Principal.RunLevel -eq 'Limited' -and $b.Actions[0].Arguments -eq '--back') "the button starts with the account: $($b.Principal.UserId), $($b.Principal.RunLevel), $($b.Actions[0].Execute) $($b.Actions[0].Arguments)"
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Back {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  public static string Seen() { var h = FindWindow("WinyWayBack", null); R r; if (h == IntPtr.Zero || !IsWindowVisible(h) || !GetWindowRect(h, out r)) return "none"; return r.l + "," + r.t + "," + (r.r - r.l) + "x" + (r.b - r.t); }
}
'@
1..2 | ForEach-Object { Start-Process "$pf\topbar\winy-office.exe" -ArgumentList '--back' }; Start-Sleep 4
$at = [Back]::Seen(); $n = @(Get-Process winy-office -ErrorAction SilentlyContinue).Count
Check ($at -match '^\d+,\d+,\d{3}x\d\d$' -and $n -eq 1) "one button is on the screen: $at, running: $n"
Get-Process winy-office -ErrorAction SilentlyContinue | Stop-Process -Force
$key = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Authentication\LogonUI'
$home2 = (Get-CimInstance Win32_UserProfile | Where-Object SID -eq "$($user.SID)").LocalPath
Check ([bool](Get-ChildItem "$home2\Desktop\*.lnk" -ErrorAction SilentlyContinue)) "a way back is on its desktop ($home2)"
$t = Get-ScheduledTask 'Winy-lend' -ErrorAction SilentlyContinue
Check ($t -and $t.Principal.UserId -in 'SYSTEM', 'S-1-5-18' -and -not $t.Triggers) 'the task that changes the account runs only when asked'
# when the change of accounts is forbidden nothing may be handed over
$policy = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System'
Set-ItemProperty $policy HideFastUserSwitching 1 -Type DWord
Check ((Winy $new 'lend', 'enter') -ne 0 -and (Get-ItemProperty $key).SelectedUserSID -ne "$($user.SID)") "a rule against it is said, nothing changes: $said"
Remove-ItemProperty $policy HideFastUserSwitching
# The machines of GitHub sign themselves in again at once, which also writes the last account again: so it is watched all the time.
$watch = Start-Job -ArgumentList $key, "$($user.SID)" {
    param($key, $sid)
    $seen = [Collections.Generic.List[string]]::new(); $end = (Get-Date).AddSeconds(25)
    while ((Get-Date) -lt $end) {
        $line = ("$(query session 2>$null | Select-String 'console')" -replace '\s+', ' ').Trim(' ', '>')
        $now = "$(if ((Get-ItemProperty $key).SelectedUserSID -eq $sid) { 'offers Pinjam' } else { 'offers another' }), $line"
        if (-not $seen.Count -or $seen[$seen.Count - 1] -ne $now) { $seen.Add($now) }
        Start-Sleep -Milliseconds 100
    }
    $seen
}
Start-Sleep 5
Check ((Winy $new 'lend', 'enter') -eq 0) "handed over: $said"
$seen = @(Receive-Job $watch -Wait)
Check ([bool]($seen -match '^offers Pinjam')) "the sign-in screen is told to offer the account: $($seen -join ' -> ')"
Check ([bool]($seen -notmatch 'runneradmin \d+ Active')) "the session of the owner leaves the screen: $($seen -join ' -> '); $((Install-Log 2) -replace '%0A', ' / ')"
$a = try { As-Borrower "$o\plain.txt" } catch { "$_" }
Check ($a -contains "no $o\plain.txt") "and the office files are closed: $($a -join ', ')"

Write-Host '== off'
Check ((Winy $new 'lend', 'off') -eq 0) "lending is over: $said"
Check (-not (Get-LocalUser Pinjam).Enabled) 'nobody can sign in to the account'
$later | ForEach-Object { Remove-Item $_ }
$diff = Compare-Object $before (Permissions)
$sid = [string]$user.SID
Check (-not (Permissions | Where-Object { $_ -match $sid })) 'no entry for the account is left'
Check (-not ($diff | Where-Object { $_.InputObject -notmatch '^moved\.txt' })) "the permissions are as before: $(($diff | Where-Object { $_.InputObject -notmatch '^moved\.txt' } | Sort-Object InputObject | Select-Object -First 4 | ForEach-Object { "$($_.SideIndicator) $($_.InputObject)" }) -join ' // ')"
Check ((Winy $new 'lend', 'on', "`"$o`"") -eq 0 -and (Get-LocalUser Pinjam).Enabled) 'and it can be lent again'
$null = Winy $new 'lend', 'off'
Check (-not (Get-ScheduledTask 'Winy-lend', 'Winy-lend-back' -ErrorAction SilentlyContinue)) 'the tasks are gone'
Finish 'lending the PC'
