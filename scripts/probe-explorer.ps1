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
$exe = "$tmp\Winy.exe"; $version = Latest-Release
Invoke-WebRequest "$releases/download/$version/Winy.exe" -OutFile $exe -UseBasicParsing
$first = Look
foreach ($w in 'topbar', 'rust-settings', 'rust-explorer') { if ((Winy $exe 'install', $w, '--yes') -ne 0) { throw $said } }
$t = [Diagnostics.Stopwatch]::StartNew()
while (@(Explorers | Where-Object { Bare $_ }).Count -and $t.Elapsed.TotalSeconds -lt 240) { Start-Sleep 2 }
Write-Host "::notice title=$version on $([Environment]::OSVersion.Version)::before: $first%0Aafter $([int]$t.Elapsed.TotalSeconds) s: $(Look)"
# what Windows calls its own pages: that is what Winy has to recognize
function Pages { $sh = New-Object -ComObject Shell.Application; @(foreach ($w in $sh.Windows()) { $path = try { $w.Document.Folder.Self.Path } catch { "error: $_" }; $view = try { $w.Document.GetType().Name + '/' + $w.Document.ViewMode } catch { 'no view' }; "name '$($w.LocationName)' url '$($w.LocationURL)' path '$path' view $view hwnd $($w.HWND)" }) -join '; ' }
function Page($title, $open) {
    [U]::CloseAll('CabinetWClass'); Start-Sleep 2; Explorers | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    $t = [Diagnostics.Stopwatch]::StartNew(); & $open | Out-Null; $out = @("-- $("$open".Trim())"); $last = ''
    while ($t.Elapsed.TotalSeconds -lt 14) { $now = Pages; if ($now -ne $last) { $out += "$([math]::Round($t.Elapsed.TotalSeconds, 1)) s: $now"; $last = $now }; Start-Sleep -Milliseconds 150 }
    $out += Look; Write-Host "::notice title=$title::$($out -join '%0A')"
}
$lnk = @(Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu", "$env:ProgramData\Microsoft\Windows\Start Menu" -Recurse -Filter '*xplorer*.lnk' | ForEach-Object FullName)
Write-Host "::notice title=shortcuts::$($lnk -join '%0A')"
Page 'explorer alone' { Start-Process explorer.exe }
Page 'This PC' { Start-Process explorer.exe 'shell:MyComputerFolder' }
Page 'quick access' { Start-Process explorer.exe 'shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}' }
Page 'the recycle bin' { Start-Process explorer.exe 'shell:RecycleBinFolder' }
Page 'the shortcut in Start' { $f = $lnk | Where-Object { $_ -match 'File Explorer' } | Select-Object -First 1; (New-Object -ComObject Shell.Application).ShellExecute($f) }
Page 'the app by its id' { Start-Process explorer.exe 'shell:AppsFolder\Microsoft.Windows.Explorer' }
