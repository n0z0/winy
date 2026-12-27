# "Restart" after an update, on a throwaway machine: what was open comes back with what it had open, a picture nobody has saved is
# not thrown away, and the help text of wintools.exe does not pop up.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=restart::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$(Install-Log 25)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class W {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out R r);
    public struct R { public int l, t, r, b; }
}
'@
$exe, $tools = "$home_\Winy.exe", "$pf\wintools\wintools.exe"
function Open { @(Get-CimInstance Win32_Process -Filter "Name='wintools.exe'") }
function Lines { (Open | ForEach-Object { ($_.CommandLine -replace '^"[^"]*"\s*', '').Trim() } | Sort-Object) -join ' ; ' }
function Newer { Move-Item $tools "$tools.old$(Get-Random)"; Copy-Item (Get-ChildItem "$tools.old*" | Select-Object -Last 1).FullName $tools; (Get-Item $tools).LastWriteTime = Get-Date }

$null = Winy $new 'install', 'wintools', '--yes'
$text = "$tmp\a text.txt"; Set-Content $text 'hello'
Start-Process $tools -ArgumentList 'notepad', "`"$text`""; Start-Process $tools -ArgumentList 'calc'; Start-Process $tools -ArgumentList 'clock'
Start-Sleep 6
$before = Lines; $pids = @(Open | ForEach-Object ProcessId)
Check ($pids.Count -ge 3) "open: $before"
Newer
Check ((Winy $exe 'autoupdate', 'restart', 'all') -eq 0) 'the restart went through'
Start-Sleep 5
Check (-not (Open | Where-Object { $_.ProcessId -in $pids })) 'none runs the old version'
Check ((Lines) -eq $before) "the same are open again: $(Lines)"
Check ([W]::FindWindow('#32770', 'Winy') -eq [IntPtr]::Zero) 'no help text pops up'

Write-Host '== a picture nobody has saved'
Open | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
$p = Start-Process $tools -ArgumentList 'paint' -PassThru; Start-Sleep 5; $p.Refresh()
$h = $p.MainWindowHandle; $r = New-Object W+R; $null = [W]::GetClientRect($h, [ref]$r)
$at = { param($x, $y) [IntPtr](($y -shl 16) -bor $x) }
$x, $y = [int]($r.r / 2), [int]($r.b / 2)
$null = [W]::PostMessage($h, 0x201, [IntPtr]1, (& $at $x $y)); foreach ($i in 1..20) { $null = [W]::PostMessage($h, 0x200, [IntPtr]1, (& $at ($x + 3 * $i) ($y + 2 * $i))) }
$null = [W]::PostMessage($h, 0x202, [IntPtr]0, (& $at ($x + 60) ($y + 40))); Start-Sleep 2
Newer
$code = Winy $exe 'autoupdate', 'restart', 'all'
$p.Refresh()
Check (-not $p.HasExited) 'the drawing is still open'
Check ($code -ne 0) 'and Winy says that a program still runs the old version'
Open | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
$null = Winy $exe 'rollback', '--yes'
Finish 'restart'
