# What Winy noticed can be copied or saved to ask an AI about it, on a throwaway machine with a real desktop: the page is opened,
# its first two lines are clicked, and the text has the program whole but not the name of the account.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=ask::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 10)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class A {
  delegate bool Each(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  public static void Click(int x, int y) { SetCursorPos(x, y); mouse_event(1, 1, 0, 0, IntPtr.Zero); System.Threading.Thread.Sleep(120); mouse_event(2, 0, 0, 0, IntPtr.Zero); System.Threading.Thread.Sleep(40); mouse_event(4, 0, 0, 0, IntPtr.Zero); }
  public static void Wheel(int x, int y, int notches) { SetCursorPos(x, y); for (int i = 0; i < Math.Abs(notches); i++) { mouse_event(0x800, 0, 0, unchecked((uint)(120 * Math.Sign(notches))), IntPtr.Zero); System.Threading.Thread.Sleep(15); } }
  [StructLayout(LayoutKind.Sequential)] struct G { public int size, flags; public IntPtr active, focus, capture, menu, move, caret; public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread, ref G g);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, StringBuilder s, uint flags, uint ms, out IntPtr r);
  // what stands in the field that gets the typing
  public static string Field() { var g = new G(); g.size = Marshal.SizeOf(g); if (!GetGUIThreadInfo(0, ref g)) return ""; var s = new StringBuilder(400); IntPtr r; SendMessageTimeout(g.focus, 0x0D, (IntPtr)400, s, 2, 2000, out r); return s.ToString(); }
  // Windows' own dialog of this program, when one is open
  public static IntPtr Dialog(int pid) { IntPtr f = IntPtr.Zero; EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid && IsWindowVisible(h)) { var s = new StringBuilder(80); GetClassName(h, s, 80); if (s.ToString() == "#32770") f = h; } return true; }, IntPtr.Zero); return f; }
}
'@
Add-Type -AssemblyName System.Windows.Forms
$null = [A]::SetProcessDPIAware()
if ((Winy $new 'install', 'rust-settings', '--yes') -ne 0) { throw $said }

# a program with a name like one of Windows, in the person's own folder
$exe = "$env:USERPROFILE\nvchost.exe"; Copy-Item "$env:SystemRoot\System32\where.exe" $exe -Force
$hash = (Get-FileHash $exe).Hash.ToLower()
New-Item -ItemType Directory -Force "$env:APPDATA\Winy" | Out-Null
$line = '1798300000000', '2026-12-27 08:31', 'autorun', 'NvHost', $exe, "`"$exe`" --token=abc123 -k", 'Run', 'unsigned' -join "`t"
[IO.File]::WriteAllText("$env:APPDATA\Winy\notices.txt", "$line`n")

$p = Start-Process "$pf\winy-settings\winy-settings.exe" 'winy-notices' -PassThru
$end = (Get-Date).AddSeconds(20)
do { Start-Sleep -Milliseconds 500; $p.Refresh() } while ($p.MainWindowHandle -eq 0 -and (Get-Date) -lt $end)
if ($p.MainWindowHandle -eq 0) { throw 'Settings did not open' }
$w = $p.MainWindowHandle; $null = [A]::SetForegroundWindow($w); Start-Sleep 3
$r = New-Object A+R; $null = [A]::GetWindowRect($w, [ref]$r)
$x = [int]($r.l + ($r.r - $r.l) * 0.6)
function Clip { try { [Windows.Forms.Clipboard]::GetText() } catch { '' } }
[Windows.Forms.Clipboard]::Clear()

# down the page until something is copied: the first line that can be clicked
$y = $r.t + 60; $all = ''
while (-not $all -and $y -lt $r.b - 40) { [A]::Click($x, $y); Start-Sleep -Milliseconds 350; $all = Clip; if (-not $all) { $y += 14 } }
$found = $y
Write-Host "::notice title=copied at $($y - $r.t) of $($r.b - $r.t)::$(($all -replace '%', '%25') -replace "`r`n", '%0A')"
Check ($all -match 'nvchost\.exe' -and $all -match 'NvHost') 'the list is on the clipboard'
Check ($all -match [regex]::Escape(':\Users\(user)\nvchost.exe')) 'the path is whole, with the account left out'
Check ($all -notmatch [regex]::Escape($env:USERNAME) -and $all -notmatch [regex]::Escape($env:COMPUTERNAME)) 'neither the account nor the PC is named'
Check ($all -match '--token=\(hidden\)' -and $all -notmatch 'abc123') 'the password in the command is left out'
Check ($all -match 'svchost\.exe') 'it says which program of Windows the name imitates'

# the next line saves the same
$file = "$tmp\noticed.txt"; $d = [IntPtr]::Zero
while ($d -eq [IntPtr]::Zero -and $y -lt $r.b - 40) { $y += 14; [A]::Click($x, $y); Start-Sleep -Milliseconds 900; $d = [A]::Dialog($p.Id) }
Check ($d -ne [IntPtr]::Zero) 'Windows asks where to save'
Start-Sleep 3; $null = [A]::SetForegroundWindow($d)
# the first dialog of a new machine can lose letters: Enter only when the name stands there
$typed = @()
foreach ($try in 1..6) { [Windows.Forms.SendKeys]::SendWait("^a$file"); Start-Sleep 1; $typed += [A]::Field(); if ($typed[-1] -eq $file) { break }; Start-Sleep 1 }
[Windows.Forms.SendKeys]::SendWait('{ENTER}')
$end = (Get-Date).AddSeconds(15); while (-not (Test-Path $file) -and (Get-Date) -lt $end) { Start-Sleep -Milliseconds 300 }
Start-Sleep 1
Check ((Test-Path $file) -and [IO.File]::ReadAllText($file) -eq $all) "the file has the same text (typed: '$($typed -join "', '")')"

# one program alone, with the hash of its file. The page has 15 lines of 52 pixels: copy, save, the day, the program, its seven
# details, copy (the 12th), a gap, "Clear the list" and a remark
[Windows.Forms.Clipboard]::Clear(); $null = [A]::SetForegroundWindow($w); Start-Sleep 1
$first = $found + 10; $rest = [int](14.5 * 52) + 24
if ($first + $rest -gt $r.b) { [A]::Wheel($x, [int](($r.t + $r.b) / 2), -40); Start-Sleep 2; $y = $r.b - 24 - [int](3.5 * 52) } else { $y = $first + 11 * 52 }
[A]::Click($x, $y); Start-Sleep 2; $one = Clip
Write-Host "::notice title=one program, clicked at $($y - $r.t)::$(($one -replace '%', '%25') -replace "`r`n", '%0A')"
Check ($one -match 'nvchost\.exe' -and $one -match $hash) 'one program alone has the hash of its file'
Stop-Process -Id $p.Id -Force

# a command that is not to be read (Base64) is told as text, without the account and the password in it; it is never run
$says = "Write-Output 'winy test' # $env:USERNAME --token abc123"; $code = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($says))
$ps = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
$line = '1798300000000', '2026-12-27 08:31', 'autorun', '\Up', $ps, "`"$ps`" -WindowStyle Hidden -enc $code", 'Timed 3', 'tool' -join "`t"
[IO.File]::WriteAllText("$env:APPDATA\Winy\notices.txt", "$line`n")
$p = Start-Process "$pf\winy-settings\winy-settings.exe" 'winy-notices' -PassThru
$end = (Get-Date).AddSeconds(20); do { Start-Sleep -Milliseconds 500; $p.Refresh() } while ($p.MainWindowHandle -eq 0 -and (Get-Date) -lt $end)
$w = $p.MainWindowHandle; $null = [A]::SetForegroundWindow($w); Start-Sleep 3; $null = [A]::GetWindowRect($w, [ref]$r)
$x = [int]($r.l + ($r.r - $r.l) * 0.6); [Windows.Forms.Clipboard]::Clear(); $y = $r.t + 60; $all = ''
while (-not $all -and $y -lt $r.b - 40) { [A]::Click($x, $y); Start-Sleep -Milliseconds 350; $all = Clip; if (-not $all) { $y += 14 } }
Write-Host "::notice title=a disguised command::$(($all -replace '%', '%25') -replace "`r`n", '%0A')"
Check ($all -match 'WindowStyle Hidden -enc' -and $all -match "Write-Output 'winy test'") 'the switches and the text behind the code are there'
Check ($all.Length -gt 0 -and -not $all.Contains($code) -and $all -notmatch 'abc123' -and $all -notmatch [regex]::Escape($env:USERNAME)) 'neither the code nor the account nor the password is'
Stop-Process -Id $p.Id -Force
if ($bad.Count) { throw "$($bad.Count) of $count checks are wrong" }
Write-Host "::notice title=ask::$count checks passed"
