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
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("advapi32.dll")] static extern bool OpenProcessToken(IntPtr p, uint a, out IntPtr t);
  [DllImport("advapi32.dll")] static extern bool GetTokenInformation(IntPtr t, int c, out int v, int n, out int got);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  public static int Owner(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return (int)p; }
  public static IntPtr[] Windows(string cls) { var v = new List<IntPtr>(); EnumWindows((h, l) => { if (Name(h) == cls && IsWindowVisible(h)) v.Add(h); return true; }, IntPtr.Zero); return v.ToArray(); }
  public static string Name(IntPtr h) { var s = new StringBuilder(80); GetClassName(h, s, 80); return s.ToString(); }
  public static string Title(IntPtr h) { var s = new StringBuilder(400); GetWindowText(h, s, 400); return s.ToString(); }
  public static R Rect(IntPtr h) { R r; GetWindowRect(h, out r); return r; }
  // 1: with administrator rights, 0: without, -1: cannot tell
  public static int Elevated(IntPtr process) { IntPtr t; if (!OpenProcessToken(process, 8, out t)) return -1; int v, n; bool ok = GetTokenInformation(t, 20, out v, 4, out n); CloseHandle(t); return ok ? v : -1; }
  public static void Click(int x, int y, bool right) { SetCursorPos(x, y); Thread.Sleep(250); mouse_event(right ? 8u : 2u, 0, 0, 0, IntPtr.Zero); Thread.Sleep(80); mouse_event(right ? 16u : 4u, 0, 0, 0, IntPtr.Zero); }
  // all down, all up in the other order
  public static void Keys(params byte[] k) { foreach (var x in k) { keybd_event(x, 1, 0, IntPtr.Zero); Thread.Sleep(40); } Array.Reverse(k); foreach (var x in k) { keybd_event(x, 1, 2, IntPtr.Zero); Thread.Sleep(40); } }
  public static uint[] Menu() { var v = new List<uint>(); foreach (var h in Windows("#32768")) { var m = SendMessage(h, 0x1E1, IntPtr.Zero, IntPtr.Zero); int n = GetMenuItemCount(m); for (int i = 0; i < n; i++) v.Add(GetMenuItemID(m, i)); } return v.ToArray(); }
}
'@
$null = [A]::SetProcessDPIAware()
function Until($seconds, $what) { $t = [Diagnostics.Stopwatch]::StartNew(); while (-not (& $what) -and $t.Elapsed.TotalSeconds -lt $seconds) { Start-Sleep -Milliseconds 200 }; [bool](& $what) }
function Front { $h = [A]::GetForegroundWindow(); "'$([A]::Title($h))' $([A]::Name($h)) of $((Get-Process -Id ([A]::Owner($h)) -ErrorAction SilentlyContinue).Name)" }
if ([A]::Title([A]::GetForegroundWindow()) -eq 'Microsoft account') { Stop-Process -Id ([A]::Owner([A]::GetForegroundWindow())) -Force; Start-Sleep 3 }

# a program of its own with a name that nothing else has, before the files are listed
$where = 'C:\ujian'; New-Item -ItemType Directory $where -Force | Out-Null
Copy-Item "$env:windir\System32\charmap.exe" "$where\zzujianadmin.exe"; Set-Content "$where\zzujiansurat.txt" 'text'
$s = (New-Object -ComObject WScript.Shell).CreateShortcut("$where\pintas.lnk"); $s.TargetPath = "$where\zzujianadmin.exe"; $s.Save()
if ((Winy $new 'install', 'rust-search', 'rust-explorer-app', '--yes') -ne 0) { throw $said }

# the card with the rights of a person who is no administrator right now, as after signing in
Get-Process winy-launcher -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
$me = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -RunLevel Limited -LogonType Interactive
Register-ScheduledTask -TaskName 'test-card' -Action (New-ScheduledTaskAction -Execute "$pf\winy-search\winy-launcher.exe") -Principal $me -Force | Out-Null
Start-ScheduledTask 'test-card'
Check (Until 20 { @(Get-Process winy-launcher -ErrorAction SilentlyContinue).Count -eq 1 }) 'the search card is there'
Start-Sleep 5; $card = [A]::Elevated((Get-Process winy-launcher).Handle)
$lua = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System').PSObject.Properties | Where-Object Name -in 'EnableLUA', 'ConsentPromptBehaviorAdmin' | ForEach-Object { "$($_.Name)=$($_.Value)" }
Write-Host "::notice title=rights::the card has administrator rights: $card; $($lua -join ', ')"

# types into the card and presses the keys; what runs then
function Ask($text, $process, [byte[]]$keys) {
    Get-Process $process -ErrorAction SilentlyContinue | Stop-Process -Force
    foreach ($h in [A]::Windows('RustExplorer')) { $null = [A]::PostMessage($h, 0x10, 0, 0) }
    foreach ($try in 1..3) {
        if (-not [A]::Windows('rs_launcher').Count) { [A]::Keys(0x12, 0x20) } # Alt+Space
        if (Until 5 { [A]::Name([A]::GetForegroundWindow()) -eq 'rs_launcher' }) { break }
    }
    $h = [A]::GetForegroundWindow(); $open = [A]::Name($h) -eq 'rs_launcher'
    if ($open) { foreach ($c in $text.ToCharArray()) { $null = [A]::PostMessage($h, 0x102, [int]$c, 0); Start-Sleep -Milliseconds 30 } }
    Start-Sleep 3; $front = Front
    [A]::Keys($keys)
    $null = Until 10 { @(Get-Process $process -ErrorAction SilentlyContinue).Count -gt 0 -or [A]::Windows('RustExplorer').Count -gt 0 }; Start-Sleep 1
    $p = @(Get-Process $process -ErrorAction SilentlyContinue)[0]; $rights = if ($p) { [A]::Elevated($p.Handle) } else { 'none' }
    $folders = @([A]::Windows('RustExplorer') | ForEach-Object { [A]::Title($_) }) -join ', '
    if ($p) { $p | Stop-Process -Force }; [A]::Keys(0x1B)
    @{ runs = [bool]$p; rights = $rights; folders = $folders; text = "card open $open, before the keys $front in front; $process runs $([bool]$p) with administrator rights: $rights; folders open: $folders" }
}
$enter = [byte[]](0x0D); $admin = [byte[]](0x11, 0x10, 0x0D)
$all = [ordered]@{
    'a program, Enter' = Ask 'zzujianadmin' 'zzujianadmin' $enter
    'a program, Ctrl+Shift+Enter' = Ask 'zzujianadmin' 'zzujianadmin' $admin
    'a tool of Windows, Ctrl+Shift+Enter' = Ask 'charmap' 'charmap' $admin
    'a document, Ctrl+Shift+Enter' = Ask 'zzujiansurat' 'notepad' $admin
}
Write-Host "::notice title=the search card::$(($all.Keys | ForEach-Object { "${_}: $($all[$_].text)" }) -join '%0A')"

# the short menu of a shortcut: 0x901C is "Run as administrator"
Start-Process "$pf\winy-files\winy-files.exe" "/select,`"$where\pintas.lnk`""; $null = Until 25 { [A]::Windows('RustExplorer').Count -gt 0 }; Start-Sleep 3
$h = [A]::Windows('RustExplorer')[0]; $null = [A]::ShowWindow($h, 9); $null = [A]::MoveWindow($h, 40, 20, 900, 700, $true); $null = [A]::SetWindowPos($h, -1, 0, 0, 0, 0, 3); Start-Sleep 1
$r = [A]::Rect($h); [A]::Click($r.l + 330, $r.t + 125, $true); $null = Until 10 { [A]::Windows('#32768').Count -gt 0 }; Start-Sleep 1
$menu = [A]::Menu(); [A]::Keys(0x1B)
Write-Host "::notice title=the menu of a shortcut::$(($menu | ForEach-Object { '{0:X}' -f $_ }) -join ' ')"
if (-not $Before) {
    Check $all[0].runs "Enter starts a program: $($all[0].text)"
    Check ($card -ne 0 -or $all[0].rights -eq 0) "without administrator rights: $($all[0].text)"
    foreach ($i in 1, 2) { Check ($all[$i].runs -and $all[$i].rights -eq 1) "Ctrl+Shift+Enter starts it as administrator: $($all[$i].text)" }
    Check (-not $all[3].runs) "a document is not started so: $($all[3].text)"
    Check ($menu -contains 0x901C) "the menu of a shortcut to a program has it: $(($menu | ForEach-Object { '{0:X}' -f $_ }) -join ' ')"
}
Finish 'run as administrator'
