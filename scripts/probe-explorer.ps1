# What keeps an explorer.exe alive while Winy replaces Explorer: opens things in the ways programs do and looks at the processes.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=probe::$_ (line $($_.InvocationInfo.ScriptLineNumber))"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class U {
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetShellWindow();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern int SHParseDisplayName(string n, IntPtr b, out IntPtr p, uint i, out uint o);
  [DllImport("shell32.dll")] static extern int SHOpenFolderAndSelectItems(IntPtr f, uint n, IntPtr a, uint fl);
  [DllImport("ole32.dll")] static extern int CoInitialize(IntPtr r);
  static string Name(IntPtr h) { var s = new StringBuilder(80); GetClassName(h, s, 80); return s.ToString(); }
  static int Pid(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return (int)p; }
  public static int Shell() { var h = GetShellWindow(); return h == IntPtr.Zero ? 0 : Pid(h); }
  // the windows of a process that are marked as visible and have a title: what Task Manager counts as a window
  public static string Of(int pid) { var v = new List<string>(); EnumWindows((h, l) => { if (Pid(h) == pid && IsWindowVisible(h)) { var s = new StringBuilder(200); GetWindowText(h, s, 200); int c; DwmGetWindowAttribute(h, 14, out c, 4); if (s.Length > 0) v.Add(Name(h) + "'" + s + "'" + (c != 0 ? "(cloaked " + c + ")" : "")); } return true; }, IntPtr.Zero); return string.Join(" ", v); }
  public static void MinimizeAll(string cls) { EnumWindows((h, l) => { if (Name(h) == cls && IsWindowVisible(h)) PostMessage(h, 0x112, (IntPtr)0xF020, IntPtr.Zero); return true; }, IntPtr.Zero); }
  public static void CloseAll(string cls) { EnumWindows((h, l) => { if (Name(h) == cls && IsWindowVisible(h)) PostMessage(h, 0x10, IntPtr.Zero, IntPtr.Zero); return true; }, IntPtr.Zero); }
  public static int Reveal(string path) { CoInitialize(IntPtr.Zero); IntPtr p; uint o; SHParseDisplayName(path, IntPtr.Zero, out p, 0, out o); return SHOpenFolderAndSelectItems(p, 0, IntPtr.Zero, 0); }
}
'@
function Explorers { @(Get-CimInstance Win32_Process -Filter "Name='explorer.exe'") }
function Bare($p) { $p.CommandLine -match '^"?[^"]*explorer\.exe"?\s*(/\w+\s*)*$' }
function Look {
    $shell = [U]::Shell()
    $v = foreach ($p in Explorers) {
        $mem = [int]((Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue).PrivateMemorySize64 / 1MB); $ws = [int]($p.WorkingSetSize / 1MB)
        $parent = (Get-Process -Id $p.ParentProcessId -ErrorAction SilentlyContinue).Name
        "#$($p.ProcessId)$(if ($p.ProcessId -eq $shell) { ' SHELL' }) [$($p.CommandLine)] parent $parent, private $mem MB, in RAM $ws MB, windows: $([U]::Of($p.ProcessId))"
    }
    $o = foreach ($n in 'ShellAppRuntime', 'SystemSettings', 'ApplicationFrameHost', 'winy-explorer', 'winy-shell', 'topbar') { $c = @(Get-Process $n -ErrorAction SilentlyContinue); if ($c) { "$n x$($c.Count) $([int](($c | Measure-Object WorkingSet64 -Sum).Sum / 1MB)) MB $(@($c | ForEach-Object { [U]::Of($_.Id) }) -join ' ')" } }
    $owner = if ($shell) { (Get-Process -Id $shell -ErrorAction SilentlyContinue).Name } else { 'nobody' }
    "shell window: $owner; explorer.exe: $(@($v).Count)%0A    $($v -join '%0A    ')%0A    others: $($o -join '; ')"
}
# each step: a number of seconds to wait and look, or something to do
function Stage($title, $steps) {
    Explorers | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    $out = @(); $t = [Diagnostics.Stopwatch]::StartNew()
    foreach ($s in $steps) { if ($s -is [int]) { Start-Sleep $s; $out += "$([int]$t.Elapsed.TotalSeconds) s: $(Look)" } else { & $s | Out-Null; $out += "-- $("$s".Trim())" } }
    Write-Host "::notice title=$title::$($out -join '%0A')"
}
# does a page of Settings show when what frames it (ApplicationFrameHost) is older than the shell
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class F {
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  public static string Frames() { var v = new List<string>(); EnumWindows((h, l) => { var c = new StringBuilder(80); GetClassName(h, c, 80); if (c.ToString() != "ApplicationFrameWindow") return true; var s = new StringBuilder(200); GetWindowText(h, s, 200); int k; DwmGetWindowAttribute(h, 14, out k, 4); uint p; GetWindowThreadProcessId(h, out p); v.Add("'" + s + "' " + (!IsWindowVisible(h) ? "hidden" : k != 0 ? "cloaked " + k : "SEEN") + " host " + p); return true; }, IntPtr.Zero); return string.Join("; ", v); }
}
'@
$exe = "$tmp\Winy.exe"; $version = Latest-Release
Invoke-WebRequest "$releases/download/$version/Winy.exe" -OutFile $exe -UseBasicParsing
foreach ($w in 'topbar', 'rust-settings', 'rust-explorer') { if ((Winy $exe 'install', $w, '--yes') -ne 0) { throw $said } }
$fm = "$pf\winy-explorer\winy-explorer.exe"; $out = [Collections.Generic.List[string]]::new(); $t = [Diagnostics.Stopwatch]::StartNew()
function Say($what) { $s = [U]::Shell(); $out.Add("$([int]$t.Elapsed.TotalSeconds) s, $what`: frames $([F]::Frames()); shell $(if ($s) { (Get-Process -Id $s -ErrorAction SilentlyContinue).Name }); ApplicationFrameHost $(@(Get-Process ApplicationFrameHost -ErrorAction SilentlyContinue | ForEach-Object Id) -join ','); Settings $(@(Get-Process SystemSettings -ErrorAction SilentlyContinue).Count); bare explorer $(@(Explorers | Where-Object { Bare $_ }).Count)") }
function Open-Page($what) { Start-Process $fm '--settings ms-settings:easeofaccess-display'; foreach ($n in 4, 8, 12) { Start-Sleep $n; Say "$what" } }
function Close-Page { [U]::CloseAll('ApplicationFrameWindow'); Start-Sleep 4 }
Open-Page 'page while Explorer is the shell'; Close-Page; Say 'closed'
$calc = Get-AppxPackage Microsoft.WindowsCalculator -ErrorAction SilentlyContinue
if ($calc) { Start-Process explorer.exe "shell:AppsFolder\$($calc.PackageFamilyName)!App"; Start-Sleep 8; Say 'calculator' } else { Say 'no calculator' }
while (@(Explorers | Where-Object { Bare $_ }).Count -and $t.Elapsed.TotalSeconds -lt 240) { Start-Sleep 2 }
Start-Sleep 12; Say 'Explorer was ended, the stand-in runs'
Open-Page 'page with the old frame host'; Close-Page; Say 'closed'
Open-Page 'the same again'; Close-Page; Say 'closed'
Stop-Process -Name ShellAppRuntime -Force; Start-Sleep 45; Say 'the stand-in was ended and started again by the watcher'
Open-Page 'page after that'; Close-Page; Say 'closed'
Open-Page 'the same again'
Write-Host "::notice title=$version, frames::$($out -join '%0A')"
