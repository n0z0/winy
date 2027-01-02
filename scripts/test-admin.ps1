# "Run as administrator" from the search card (Ctrl+Shift+Enter) and from the short menu of a shortcut, on a throwaway machine with a real
# desktop. Up to v0.8.55 the card showed the folder of the program instead, and the menu of a shortcut did not have it.
param([string]$Before) # Before: says what it sees and judges nothing, for the version before the change
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=run as administrator::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 8)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class A {
  delegate bool Each(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr m);
  [DllImport("user32.dll")] static extern uint GetMenuItemID(IntPtr m, int i);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool r);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern bool RegisterHotKey(IntPtr h, int id, uint m, uint k);
  [DllImport("user32.dll")] static extern bool UnregisterHotKey(IntPtr h, int id);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("advapi32.dll")] static extern bool OpenProcessToken(IntPtr p, uint a, out IntPtr t);
  [DllImport("advapi32.dll")] static extern bool GetTokenInformation(IntPtr t, int c, out int v, int n, out int got);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(long p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  public static string At(int x, int y) { return Name(GetAncestor(WindowFromPoint(((long)y << 32) | (uint)x), 2)); }
  public static int Owner(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return (int)p; }
  public static IntPtr[] Windows(string cls) { var v = new List<IntPtr>(); EnumWindows((h, l) => { if (Name(h) == cls && IsWindowVisible(h)) v.Add(h); return true; }, IntPtr.Zero); return v.ToArray(); }
  public static string Name(IntPtr h) { var s = new StringBuilder(80); GetClassName(h, s, 80); return s.ToString(); }
  public static string Title(IntPtr h) { var s = new StringBuilder(400); GetWindowText(h, s, 400); return s.ToString(); }
  public static R Rect(IntPtr h) { R r; GetWindowRect(h, out r); return r; }
  // 1: with administrator rights, 0: without, -1: cannot tell
  public static int Elevated(IntPtr process) { IntPtr t; if (!OpenProcessToken(process, 8, out t)) return -1; int v, n; bool ok = GetTokenInformation(t, 20, out v, 4, out n); CloseHandle(t); return ok ? v : -1; }
  public static void Click(int x, int y, bool right) { SetCursorPos(x, y); Thread.Sleep(250); mouse_event(right ? 8u : 2u, 0, 0, 0, IntPtr.Zero); Thread.Sleep(80); mouse_event(right ? 16u : 4u, 0, 0, 0, IntPtr.Zero); }
  // whether another program has Alt+Space
  public static bool Taken() { if (!RegisterHotKey(IntPtr.Zero, 77, 1, 0x20)) return true; UnregisterHotKey(IntPtr.Zero, 77); return false; }
  // all down, all up in the other order
  public static void Keys(params byte[] k) { foreach (var x in k) { keybd_event(x, 1, 0, IntPtr.Zero); Thread.Sleep(40); } for (int i = k.Length - 1; i >= 0; i--) { keybd_event(k[i], 1, 2, IntPtr.Zero); Thread.Sleep(40); } }
  public static uint[] Menu() { var v = new List<uint>(); foreach (var h in Windows("#32768")) { var m = SendMessage(h, 0x1E1, IntPtr.Zero, IntPtr.Zero); int n = GetMenuItemCount(m); for (int i = 0; i < n; i++) v.Add(GetMenuItemID(m, i)); } return v.ToArray(); }
}
'@
$null = [A]::SetProcessDPIAware(); Add-Type -AssemblyName System.Drawing
function Until($seconds, $what) { $t = [Diagnostics.Stopwatch]::StartNew(); while (-not (& $what) -and $t.Elapsed.TotalSeconds -lt $seconds) { Start-Sleep -Milliseconds 200 }; [bool](& $what) }
function Front { $h = [A]::GetForegroundWindow(); "'$([A]::Title($h))' $([A]::Name($h)) of $((Get-Process -Id ([A]::Owner($h)) -ErrorAction SilentlyContinue).Name)" }
if ([A]::Title([A]::GetForegroundWindow()) -eq 'Microsoft account') { Stop-Process -Id ([A]::Owner([A]::GetForegroundWindow())) -Force; Start-Sleep 3 }

# a program of its own with a name that nothing else has, before the files are listed
$where = 'C:\ujian'; New-Item -ItemType Directory $where -Force | Out-Null
Add-Type -TypeDefinition 'class P { static void Main() { System.Threading.Thread.Sleep(90000); } }' -OutputAssembly "$where\zzujianadmin.exe" -OutputType WindowsApplication; Set-Content "$where\zzujiansurat.txt" 'text'
$s = (New-Object -ComObject WScript.Shell).CreateShortcut("$where\pintas.lnk"); $s.TargetPath = "$where\zzujianadmin.exe"; $s.Save()
if ((Winy $new 'install', 'rust-search', 'rust-explorer-app', '--yes') -ne 0) { throw $said }
$listed = Until 60 { "$(& "$pf\winy-search\winy-search.exe" zzujian)" -match 'zzujianadmin.exe[\s\S]*|zzujiansurat.txt' -and "$(& "$pf\winy-search\winy-search.exe" zzujiansurat)" -match 'zzujiansurat.txt' }
Check $listed "the search has listed the files: $(& "$pf\winy-search\winy-search.exe" zzujian)"

# the card with the rights of a person who is no administrator right now, as after signing in
Get-Process winy-launcher -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
$me = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -RunLevel Limited -LogonType Interactive
Register-ScheduledTask -TaskName 'test-card' -Action (New-ScheduledTaskAction -Execute "$pf\winy-search\winy-launcher.exe") -Principal $me -Force | Out-Null
Start-ScheduledTask 'test-card'
Check (Until 20 { @(Get-Process winy-launcher -ErrorAction SilentlyContinue).Count -eq 1 }) 'the search card is there'
Start-Sleep 5; $card = [A]::Elevated((Get-Process winy-launcher).Handle)
$lua = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System').PSObject.Properties | Where-Object Name -in 'EnableLUA', 'ConsentPromptBehaviorAdmin' | ForEach-Object { "$($_.Name)=$($_.Value)" }
Write-Host "::notice title=rights::the card has administrator rights: $card; $($lua -join ', ')"

# Windows 11 opens a terminal, its search or Start by itself on these machines. A terminal is only put away: the test itself may run in one
function Clear-Way { foreach ($i in 1..4) { $h = [A]::GetForegroundWindow(); $n = (Get-Process -Id ([A]::Owner($h)) -ErrorAction SilentlyContinue).Name
    if ($n -eq 'WindowsTerminal') { $null = [A]::ShowWindow($h, 6) } elseif ($n -match 'StartMenu|SearchHost|ShellExperience') { [A]::Keys(0x1B) } else { return }; Start-Sleep 1 } }
function Card { [A]::Name([A]::GetForegroundWindow()) -eq 'rs_launcher' }
function Folders { @(@([A]::Windows('RustExplorer')) + @([A]::Windows('CabinetWClass')) | ForEach-Object { [A]::Title($_) }) -join ', ' }
# some points of the screen
function Look($x, $y, $w, $h) {
    $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x, $y, 0, 0, $b.Size); $g.Dispose()
    for ($i = 2; $i -lt $w; $i += 8) { for ($j = 2; $j -lt $h; $j += 8) { $b.GetPixel($i, $j).ToArgb() } }; $b.Dispose()
}
# types into the card, clicks the first row with the right button or not, and presses the keys; what runs then
function Ask($text, $process, $keys, [switch]$Menu) {
    $store = $process -eq 'WindowsTerminal'; $terminals = [A]::Windows('CASCADIA_HOSTING_WINDOW_CLASS')
    if (-not $store) { Get-Process $process -ErrorAction SilentlyContinue | Stop-Process -Force }
    foreach ($h in @([A]::Windows('RustExplorer')) + @([A]::Windows('CabinetWClass'))) { $null = [A]::PostMessage($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
    $steps = @(); $open = $false
    foreach ($try in 1..6) {
        foreach ($i in 1..2) { if ($try -gt 1 -and (Card)) { [A]::Keys(0x1B); Start-Sleep 1 } } # its menu, then the card
        Clear-Way; $null = [A]::SetCursorPos(2, 2) # a card that grows under the pointer selects the row there
        if (-not [A]::Windows('rs_launcher').Count) { [A]::Keys(0x12, 0x20) } # Alt+Space
        if (-not (Until 4 { Card })) { $steps += "not in front: $(Front), card $([A]::Windows('rs_launcher').Count), Alt+Space taken $([A]::Taken())"; continue }
        Start-Sleep 1; $h = @([A]::Windows('rs_launcher'))[0]; if (-not $h) { $steps += "went away: $(Front)"; continue } # with a window that came over it
        if (Card) { [A]::Keys(0x11, 0x41); [A]::Keys(0x08) } # what was typed before
        foreach ($c in $text.ToCharArray()) { $null = [A]::PostMessage($h, 0x102, [IntPtr][int]$c, [IntPtr]::Zero); Start-Sleep -Milliseconds 30 }
        Start-Sleep 3; $r = [A]::Rect($h)
        $open = Card; $steps += "card $($r.r - $r.l) x $($r.b - $r.t), before the keys $(Front)"
        if ($Menu -and $open) { # the rows are 52 high, and above them may stand what was searched for last
            $k = ($r.r - $r.l) / 680; $x = $r.l + [int](200 * $k); $y = $r.t + [int]((98 + ([Math]::Round(($r.b - $r.t) / $k) - 106) % 52) * $k)
            $null = [A]::SetCursorPos($x, $y); Start-Sleep 1; $was = Look ($x + 4) ($y + 4) ([int](240 * $k)) ([int](64 * $k))
            [A]::Click($x, $y, $true); Start-Sleep 1; $is = Look ($x + 4) ($y + 4) ([int](240 * $k)) ([int](64 * $k))
            $new = @(0..($was.Count - 1) | Where-Object { $was[$_] -ne $is[$_] }).Count; $open = (Card) -and $new -gt $was.Count / 2; $steps += "its menu: $new of $($was.Count) points are new"
        }
        if ($open) { break } # another window came over it: once more
    }
    $new = { if ($store) { [A]::Windows('CASCADIA_HOSTING_WINDOW_CLASS') | Where-Object { $_ -notin $terminals -and [A]::Title($_) -notmatch 'wsl' } | ForEach-Object { Get-Process -Id ([A]::Owner($_)) } } else { Get-Process $process -ErrorAction SilentlyContinue } }
    if ($open) {
        foreach ($k in $keys) { [A]::Keys($k); Start-Sleep -Milliseconds 300 }
        $null = Until 12 { @(& $new).Count -gt 0 -or (Folders) }; Start-Sleep 1
    }
    $p = @(& $new)[0]; $rights = if ($p) { [A]::Elevated($p.Handle) } else { 'none' }; $f = Folders
    if ($store) { [A]::Windows('CASCADIA_HOSTING_WINDOW_CLASS') | Where-Object { $_ -notin $terminals } | ForEach-Object { $null = [A]::PostMessage($_, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) } } elseif ($p) { $p | Stop-Process -Force }
    if (Card) { [A]::Keys(0x1B); $steps += 'the card stayed' }
    @{ runs = [bool]$p; rights = $rights; folders = $f; text = "$process runs $([bool]$p) with administrator rights: $rights; folders open: $f; $($steps -join '; ')" }
}
$enter = , [byte[]](0x0D); $admin = , [byte[]](0x11, 0x10, 0x0D); $second = [byte[]](0x28), [byte[]](0x0D)
$all = [ordered]@{
    'a program, Enter' = Ask 'zzujianadmin' 'zzujianadmin' $enter
    'a program, Ctrl+Shift+Enter' = Ask 'zzujianadmin' 'zzujianadmin' $admin
    'a tool of Windows, Ctrl+Shift+Enter' = Ask 'regedit' 'regedit' $admin
    'a tool of Windows, second line of its menu' = Ask 'regedit' 'regedit' $second -Menu
    'an app by its name, Ctrl+Shift+Enter' = Ask 'Character Map' 'charmap' $admin
    'an app of the store, Ctrl+Shift+Enter' = Ask 'Terminal' 'WindowsTerminal' $admin
    'an app by its name, second line of its menu' = Ask 'Character Map' 'charmap' $second -Menu
    'a document, Ctrl+Shift+Enter' = Ask 'zzujiansurat' 'notepad' $admin
}
if ($card -ne 0) { Write-Host '::warning::the card has administrator rights itself here: only the program, the app and the document tell the versions apart' }
Write-Host "::notice title=the search card::$(($all.Keys | ForEach-Object { "${_}: $($all[$_].text)" }) -join '%0A')"

# the short menu of a shortcut: 0x901C is "Run as administrator"
Start-Process "$pf\winy-files\winy-files.exe" "/select,`"$where\pintas.lnk`""; $null = Until 25 { [A]::Windows('RustExplorer').Count -gt 0 }; Start-Sleep 3
$h = [A]::Windows('RustExplorer')[0]; $null = [A]::ShowWindow($h, 9); $null = [A]::MoveWindow($h, 40, 20, 900, 700, $true); $null = [A]::SetWindowPos($h, -1, 0, 0, 0, 0, 3); Start-Sleep 1
$r = [A]::Rect($h); $x = $r.l + 330; $y = $r.t + 125
# Start of Windows 11 opens by itself a while after the card, and would get the click. One click only: a menu that does not come is a fault
foreach ($i in 1..6) { Clear-Way; if (Until 2 { [A]::At($x, $y) -eq 'RustExplorer' }) { break } }
$over = "under the mouse $([A]::At($x, $y)), in front $(Front)"
[A]::Click($x, $y, $true); $null = Until 10 { [A]::Windows('#32768').Count -gt 0 }; Start-Sleep 1
$menu = [A]::Menu(); [A]::Keys(0x1B)
Write-Host "::notice title=the menu of a shortcut::$(($menu | ForEach-Object { '{0:X}' -f $_ }) -join ' ')"
if (-not $Before) {
    Check $all[0].runs "Enter starts a program: $($all[0].text)"
    Check ($card -ne 0 -or $all[0].rights -eq 0) "without administrator rights: $($all[0].text)"
    foreach ($i in 1..6) { if ($i -eq 5 -and -not (Get-AppxPackage Microsoft.WindowsTerminal)) { Write-Host '::warning::no terminal here'; continue }; Check ($all[$i].runs -and $all[$i].rights -eq 1) "$(@($all.Keys)[$i]) starts it as administrator: $($all[$i].text)" }
    Check ($all[7].folders -and -not $all[7].runs) "a document is shown in its folder: $($all[7].text)"
    Check ($menu -contains 0x901C) "the menu of a shortcut to a program has it: $(($menu | ForEach-Object { '{0:X}' -f $_ }) -join ' '); $over"
}
Finish 'run as administrator'
