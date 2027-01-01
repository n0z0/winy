# Which places change when a scheduled task is switched off and on: what the bar waits for, and what else it could.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=enable::$_ (line $($_.InvocationInfo.ScriptLineNumber))"; exit 1 }
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Threading;
public class K {
  [DllImport("advapi32.dll", CharSet = CharSet.Unicode)] static extern int RegOpenKeyExW(IntPtr r, string s, uint o, uint a, out IntPtr k);
  [DllImport("advapi32.dll")] static extern int RegNotifyChangeKeyValue(IntPtr k, bool sub, uint what, IntPtr e, bool async);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindFirstChangeNotificationW(string p, bool sub, uint what);
  [DllImport("kernel32.dll")] static extern bool FindNextChangeNotification(IntPtr h);
  [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr h, uint ms);
  IntPtr k, h; AutoResetEvent e; uint what;
  public K(string sub, uint w) { RegOpenKeyExW(new IntPtr(unchecked((int)0x80000002)), sub, 0, 0x20119, out k); what = w; e = new AutoResetEvent(false); }
  public K(string dir) { h = FindFirstChangeNotificationW(dir, true, 0x10 | 1 | 2); }
  public string Arm() { if (k != IntPtr.Zero) { e.Reset(); return "" + RegNotifyChangeKeyValue(k, true, what, e.SafeWaitHandle.DangerousGetHandle(), true); } while (WaitForSingleObject(h, 0) == 0) FindNextChangeNotification(h); return "h"; }
  public bool Hit() { return k != IntPtr.Zero ? e.WaitOne(0) : WaitForSingleObject(h, 0) == 0; }
}
'@
$c = 'SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\TaskCache'
$w = [ordered]@{ tree = [K]::new("$c\Tree", 5); treeAll = [K]::new("$c\Tree", 15); tasks = [K]::new("$c\Tasks", 5); cache = [K]::new($c, 5); files = [K]::new("$env:windir\System32\Tasks") }
$who = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -RunLevel Highest -LogonType Interactive
function Task($name, $t) { $null = Register-ScheduledTask -TaskPath '\winy-test\' -TaskName $name -Action (New-ScheduledTaskAction -Execute "$env:windir\System32\where.exe") -Trigger $t -Principal $who -Force }
Task 'timed' (New-ScheduledTaskTrigger -Once -At (Get-Date).AddDays(1) -RepetitionInterval (New-TimeSpan -Minutes 3)); Task 'logon' (New-ScheduledTaskTrigger -AtLogOn)
$s = New-Object -ComObject Schedule.Service; $s.Connect()
$said = [Collections.Generic.List[string]]::new()
function Look($name, $what) { Start-Sleep 1; $armed = @($w.Values | ForEach-Object { $_.Arm() }) -join ','; & $what; $at = @(); foreach ($ms in 1, 2) { Start-Sleep 1; $at += "$ms s: $(@($w.Keys | Where-Object { $w[$_].Hit() }) -join ' ')" }; $said.Add("$name  [$armed]  $($at -join '; ')") }
# what a task does when it only runs must not wake the bar; and how much Windows does by itself
foreach ($round in 1..3) { foreach ($t in 'timed', 'logon') { Look "$t runs" { Start-ScheduledTask -TaskPath '\winy-test\' -TaskName $t; Start-Sleep 2 } } }
foreach ($t in '\Microsoft\Windows\Registry\RegIdleBackup', '\Microsoft\Windows\Time Synchronization\SynchronizeTime', '\Microsoft\Windows\Customer Experience Improvement Program\Consolidator') { Look "$t runs" { Start-ScheduledTask $t -ErrorAction SilentlyContinue; Start-Sleep 3 } }
$count = @{}; $w.Keys | ForEach-Object { $count[$_] = 0 }; $null = $w.Values | ForEach-Object { $_.Arm() }
foreach ($i in 1..100) { Start-Sleep 1; foreach ($k in @($w.Keys)) { if ($w[$k].Hit()) { $count[$k]++; $null = $w[$k].Arm() } } }
$said.Add("100 seconds of Windows alone, seconds with a change: $(@($w.Keys | ForEach-Object { "$_ $($count[$_])" }) -join ', ')")
Look 'at last: timed off' { $null = Disable-ScheduledTask -TaskPath '\winy-test\' -TaskName 'timed' }
Write-Host "::notice title=who notices::$(($said -replace '%', '%25') -join '%0A')"
