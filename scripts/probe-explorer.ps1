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
    "explorer.exe: $(@($v).Count)%0A    $($v -join '%0A    ')%0A    others: $($o -join '; ')"
}
function Stage($title, $open, $close, $times = @(4, 20, 60, 100)) {
    Explorers | Where-Object { -not (Bare $_) } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    $out = @(); $t = [Diagnostics.Stopwatch]::StartNew(); & $open | Out-Null; $closed = $false
    foreach ($s in $times) {
        while ($t.Elapsed.TotalSeconds -lt $s) { Start-Sleep -Milliseconds 300 }
        $out += "$s s: $(Look)"
        if ($close -and -not $closed) { & $close | Out-Null; $closed = $true; $out += '-- its window is closed now' }
    }
    Write-Host "::notice title=$title::$($out -join '%0A')"
}
$exe = "$tmp\Winy.exe"; $version = Latest-Release
Invoke-WebRequest "$releases/download/$version/Winy.exe" -OutFile $exe -UseBasicParsing
$first = Look
foreach ($w in 'topbar', 'rust-settings', 'rust-explorer') { if ((Winy $exe 'install', $w, '--yes') -ne 0) { throw $said } }
$t = [Diagnostics.Stopwatch]::StartNew()
while (@(Explorers | Where-Object { Bare $_ }).Count -and $t.Elapsed.TotalSeconds -lt 240) { Start-Sleep 2 }
Write-Host "::notice title=$version on $([Environment]::OSVersion.Version)::before: $first%0Aafter $([int]$t.Elapsed.TotalSeconds) s: $(Look)"
Start-Sleep 35
Write-Host "::notice title=half a minute later::$(Look)"
$lnk = "$tmp\Peta karakter.lnk"; $s = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk); $s.TargetPath = "$env:SystemRoot\System32\charmap.exe"; $s.Save()
Stage 'a shortcut, as the bar of Winy opens it' { Start-Process explorer.exe "`"$lnk`"" } { Stop-Process -Name charmap -Force -ErrorAction SilentlyContinue } @(4, 20, 60, 120, 180)
Stage "a page of Windows' Settings" { Start-Process explorer.exe 'ms-settings:easeofaccess-display' } { [U]::CloseAll('ApplicationFrameWindow') } @(8, 20, 60, 100)
Stage 'a folder' { Start-Process explorer.exe 'C:\Windows' } $null
Stage 'a file in its folder' { Start-Process explorer.exe '/select,"C:\Windows\win.ini"' } $null
Stage 'show in folder, as browsers do' { [U]::Reveal('C:\Windows\win.ini') } $null
Stage 'the Control Panel' { Start-Process explorer.exe 'shell:ControlPanelFolder' } { [U]::CloseAll('CabinetWClass') }
