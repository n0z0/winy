# While Winy stands in for Explorer no explorer.exe stays: "File Explorer" opened by name, by its shortcut or by another program comes up
# as Winy Explorer, a page of Windows' Settings does not bring the whole Explorer back, and one that starts anyway is ended. Until
# v0.8.50 the start pages of Explorer (Home, This PC) stayed in a window of Windows, which took 160 MB. On a throwaway machine.
param([string]$Before = 'v0.8.50')
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=Explorer is replaced::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$($seen -join '%0A')%0A$(Install-Log 8)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class U {
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  static bool Cloaked(IntPtr h) { int c; return DwmGetWindowAttribute(h, 14, out c, 4) == 0 && c != 0; } // visible by its style, yet not to be seen
  static string Name(IntPtr h) { var s = new StringBuilder(80); GetClassName(h, s, 80); return s.ToString(); }
  public static string[] Shown(string cls) { var v = new List<string>(); EnumWindows((h, l) => { if (Name(h) == cls && IsWindowVisible(h) && !Cloaked(h)) { var s = new StringBuilder(300); GetWindowText(h, s, 300); v.Add(s.ToString()); } return true; }, IntPtr.Zero); return v.ToArray(); }
  public static void Close(string cls) { EnumWindows((h, l) => { if (Name(h) == cls && IsWindowVisible(h)) PostMessage(h, 0x10, IntPtr.Zero, IntPtr.Zero); return true; }, IntPtr.Zero); }
}
'@
$theirs, $ours, $settings = 'CabinetWClass', 'RustExplorer', 'ApplicationFrameWindow'
$seen = [Collections.Generic.List[string]]::new()
function Explorers { @(Get-CimInstance Win32_Process -Filter "Name='explorer.exe'") }
function Shells { @(Explorers | Where-Object { $_.CommandLine -match '^"?[^"]*explorer\.exe"?\s*(/\w+\s*)*$' }) }
# with a folder window in it: 140 MB and more. What only passes a shortcut on is a third of that and goes by itself after 1 to 2 minutes.
function Large { @(Explorers | Where-Object { $_.WorkingSetSize -gt 100MB }) }
function Until($seconds, $what) { $t = [Diagnostics.Stopwatch]::StartNew(); while (-not (& $what) -and $t.Elapsed.TotalSeconds -lt $seconds) { Start-Sleep -Milliseconds 200 }; [bool](& $what) }
function Close-All { foreach ($c in $theirs, $ours, $settings) { [U]::Close($c) }; $null = Until 10 { -not [U]::Shown($ours).Count -and -not [U]::Shown($theirs).Count }; Explorers | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }; Start-Sleep 1 }
function Now { $x = @(Explorers); "windows of Explorer: '$([U]::Shown($theirs) -join "', '")', of Winy Explorer: '$([U]::Shown($ours) -join "', '")', explorer.exe: $($x.Count), $([int](($x | Measure-Object WorkingSetSize -Sum).Sum / 1MB)) MB $(@($x | ForEach-Object CommandLine) -join ' + ')" }
function Note($what) { $n = "${what}: $(Now)"; $seen.Add($n); Write-Host "    $n" }
function Put($exe, $how) { foreach ($w in 'topbar', 'rust-settings', 'rust-explorer') { if ((Winy $exe $how, $w, '--yes') -ne 0) { throw "$how $w`: $said" } } }
function Desktop-Up { [U]::Shown('Progman') -contains 'rs-desktop' }
function Runs($name) { [bool](Get-Process $name -ErrorAction SilentlyContinue) }
$folder = 'C:\satu'; New-Item -ItemType Directory -Force $folder | Out-Null
$shortcut = Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu", "$env:ProgramData\Microsoft\Windows\Start Menu" -Recurse -Filter 'File Explorer.lnk' -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
$ways = [ordered]@{
    'explorer.exe alone' = { Start-Process explorer.exe }
    'This PC' = { Start-Process explorer.exe 'shell:MyComputerFolder' }
    'quick access' = { Start-Process explorer.exe 'shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}' }
    'File Explorer in the list of apps' = { Start-Process explorer.exe 'shell:AppsFolder\Microsoft.Windows.Explorer' }
}
if ($shortcut) { $ways['the shortcut of File Explorer'] = { (New-Object -ComObject Shell.Application).ShellExecute($shortcut) } }

Write-Host "== $Before"
$old = "$tmp\old.exe"; Invoke-WebRequest "$releases/download/$Before/Winy.exe" -OutFile $old -UseBasicParsing
Put $old 'install'
Check (Until 150 { (Desktop-Up) -and @(Shells).Count -eq 0 }) 'with the old version the Explorer of the sign-in is ended'
# right after the sign-in the old version ends an explorer.exe that it takes for a second desktop, so more than one try
foreach ($try in 1..3) {
    Close-All; Start-Process explorer.exe
    $null = Until 30 { [U]::Shown($theirs).Count }; Start-Sleep 5; Note "$Before, explorer.exe alone"
    if ([U]::Shown($theirs).Count) { break }
}
Check ([U]::Shown($theirs).Count -eq 1 -and [U]::Shown($ours).Count -eq 0) 'the old version leaves the window of Explorer: this test sees the fault'

Write-Host '== the new version'
Close-All; Put $new 'update' # install leaves alone what is there
foreach ($f in 'winy-explorer\winy-explorer.exe', 'winy-explorer\winy-shell.exe', 'topbar\topbar.exe') { if ((Get-FileHash "$pf\$f").Hash -ne (Get-FileHash "$root\payload\$(Split-Path -Leaf $f)").Hash) { throw "$f is not the one of this build" } }
$t = [Diagnostics.Stopwatch]::StartNew()
# the desktop is the one that takes windows over: it is shown once it watches for them
Check (Until 90 { (Runs winy-shell) -and (Runs topbar) -and (Runs ShellAppRuntime) -and (Desktop-Up) -and @(Shells).Count -eq 0 }) 'after the update the bar and the desktop are there and no Explorer'
Start-Sleep 5
foreach ($w in $ways.Keys) {
    Close-All; & $ways[$w] | Out-Null
    Check (Until 30 { [U]::Shown($ours).Count -eq 1 -and -not [U]::Shown($theirs).Count }) "$w opens Winy Explorer, and no window of Explorer stays"
    Check (Until 15 { @(Large).Count -eq 0 }) "$w leaves no explorer.exe with a folder window behind"
    Note $w
}
Close-All; Start-Process explorer.exe $folder
Check (Until 30 { @([U]::Shown($ours) -match 'satu').Count -eq 1 -and -not [U]::Shown($theirs).Count }) 'a folder opens in Winy Explorer, as before'
Note 'a folder'
Close-All; Start-Process explorer.exe 'shell:ControlPanelFolder'
$null = Until 30 { [U]::Shown($theirs).Count }; Start-Sleep 7; Note 'Control Panel'
Check ([U]::Shown($theirs).Count -eq 1) 'Control Panel, which Winy Explorer does not have, stays in its window'

Write-Host '== a page of Settings while the small stand-in of Windows is gone'
$page = { Start-Process "$pf\winy-explorer\winy-explorer.exe" '--settings ms-settings:easeofaccess-display' }
Close-All; & $page # once as usual: the process that frames it stays, tied to the stand-in that is ended next
Check (Until 45 { [U]::Shown($settings).Count -gt 0 }) 'Settings opens as usual'
Close-All; $frames = @(Get-Process ApplicationFrameHost -ErrorAction SilentlyContinue | ForEach-Object Id)
Stop-Process -Name ShellAppRuntime -Force -ErrorAction SilentlyContinue; & $page
$whole = 0; $opened = $false; $t.Restart()
while ($t.Elapsed.TotalSeconds -lt 45) { if (@(Shells).Count) { $whole++ }; if ([U]::Shown($settings).Count) { $opened = $true }; Start-Sleep -Milliseconds 500 }
Note 'Settings'
Check $opened 'Settings opens and can be seen'
Check ($whole -eq 0) "the whole Explorer does not start for it (seen $whole times)"
Check (Runs ShellAppRuntime) 'the small stand-in is back'
Check (Desktop-Up) 'the desktop of Winy was not taken away for it'
Check ($frames.Count -gt 0 -and -not @($frames | Where-Object { -not (Get-Process -Id $_ -ErrorAction SilentlyContinue) }).Count) 'what frames the other Store apps was not ended: they stay open'

Write-Host '== an Explorer that starts as the shell'
# with a desktop up it would only open a folder window
$strays = { @(Select-String -Path "$env:LOCALAPPDATA\rs-shell\log.txt" -Pattern 'stray shell explorer' -ErrorAction SilentlyContinue).Count }
Close-All; $n = & $strays
Get-CimInstance Win32_Process -Filter "Name='winy-explorer.exe'" | Where-Object { $_.CommandLine -match '--desktop' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
Stop-Process -Name ShellAppRuntime -Force -ErrorAction SilentlyContinue; Start-Process explorer.exe
Check (Until 30 { (& $strays) -gt $n }) 'an Explorer that starts as the shell is noticed'
Check (Until 45 { @(Shells).Count -eq 0 }) 'it is ended'
Check (Until 60 { (Runs ShellAppRuntime) -and (Desktop-Up) }) 'and the small stand-in and the desktop are back'
Note 'after that'

Write-Host '== an Explorer that is there when Winy starts again in the same session, as after an update'
Close-All; Stop-Process -Name winy-shell, winy-explorer, ShellAppRuntime -Force -ErrorAction SilentlyContinue; Start-Process explorer.exe
Check (Until 30 { @(Shells).Count -and [U]::Shown('Progman').Count }) 'the whole Explorer is there'
Start-ScheduledTask rs-overlay
Check (Until 30 { (Desktop-Up) -and @(Shells).Count -eq 0 }) 'it goes at once, not after the wait for the programs of the sign-in'

Write-Host '== a bar that does not stay up'
# nobody may be left without a taskbar: the one of Windows comes, with the whole Explorer
$given = { @(Select-String -Path "$env:LOCALAPPDATA\rs-shell\log.txt" -Pattern 'system shell restored' -ErrorAction SilentlyContinue).Count }
Close-All; $n = & $given
Check (Until 75 { Stop-Process -Name topbar -Force -ErrorAction SilentlyContinue; (& $given) -gt $n }) 'the bar is given up after some tries'
Check (Until 40 { @(Shells).Count -eq 1 -and [U]::Shown('Shell_TrayWnd').Count -gt 0 }) 'the taskbar of Windows is there instead'
Check ([U]::Shown($theirs).Count -eq 0 -and [U]::Shown($ours).Count -eq 0) 'and no folder window that nobody asked for'
Note 'without the bar'
schtasks /run /tn topbar | Out-Null
Check (Until 120 { (Runs topbar) -and @(Shells).Count -eq 0 -and (Runs ShellAppRuntime) -and (Desktop-Up) }) 'once the bar stays, Explorer goes again and the desktop of Winy is back'
Note 'at the end'
$log = @(Get-Content "$env:LOCALAPPDATA\rs-shell\log.txt" -Tail 45 -ErrorAction SilentlyContinue) -join '%0A'
Write-Host "::notice title=Explorer is replaced, what was seen::$($seen -join '%0A')%0A-- winy-shell%0A$log"
Finish 'Explorer is replaced'
