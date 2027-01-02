# "Run as administrator" from the search card (Ctrl+Shift+Enter) and from the short menu of a shortcut, on a throwaway machine with a real
# desktop. Up to v0.8.55 the card showed the folder of the program instead, and the menu of a shortcut did not have it.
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
  public static IntPtr At(int x, int y) { return GetAncestor(WindowFromPoint(((long)y << 32) | (uint)x), 2); }
  public static IntPtr[] All() { var v = new List<IntPtr>(); EnumWindows((h, l) => { if (IsWindowVisible(h) && Title(h) != "") v.Add(h); return true; }, IntPtr.Zero); return v.ToArray(); }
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

function Say($h) { "'$([A]::Title($h))' $([A]::Name($h)) of $((Get-Process -Id ([A]::Owner($h)) -ErrorAction SilentlyContinue).Name)" }
$where = 'C:\ujian'; New-Item -ItemType Directory $where -Force | Out-Null
Copy-Item "$env:windir\System32\charmap.exe" "$where\zzujianadmin.exe"; Set-Content "$where\zzujiansurat.txt" 'text'
$s = (New-Object -ComObject WScript.Shell).CreateShortcut("$where\pintas.lnk"); $s.TargetPath = "$where\zzujianadmin.exe"; $s.Save()
if ((Winy $new 'install', 'rust-explorer-app', '--yes') -ne 0) { throw $said }
$rows = New-Object Collections.Generic.List[string]; $none = 0
foreach ($n in 1..16) {
    if ($n % 2 -eq 0) { Start-Process explorer.exe $where; Start-Sleep 2 } # as after the card has shown a document in its folder
    Start-Process "$pf\winy-files\winy-files.exe" "/select,`"$where\pintas.lnk`""; $null = Until 25 { [A]::Windows('RustExplorer').Count -gt 0 }; Start-Sleep 3
    $h = [A]::Windows('RustExplorer')[0]; $null = [A]::ShowWindow($h, 9); $null = [A]::MoveWindow($h, 40, 20, 900, 700, $true); $null = [A]::SetWindowPos($h, -1, 0, 0, 0, 0, 3); Start-Sleep 1
    $r = [A]::Rect($h); $x = $r.l + 330; $y = $r.t + 125; $at = Say ([A]::At($x, $y)); $front = Front
    $t = [Diagnostics.Stopwatch]::StartNew(); [A]::Click($x, $y, $true)
    $seen = Until 10 { [A]::Windows('#32768').Count -gt 0 }; $ms = $t.ElapsedMilliseconds; $first = [A]::Menu().Count; Start-Sleep 1; $menu = [A]::Menu()
    $line = "${n}: seen $seen after $ms ms, entries $first then $($menu.Count), administrator $($menu -contains 0x901C)"
    if ($menu.Count -eq 0) { $none++; $line += "; under the mouse before: $at, now: $(Say ([A]::At($x, $y))); in front before: $front, now: $(Front); all: $(([A]::All() | ForEach-Object { Say $_ }) -join ', ')" }
    if ($menu.Count -eq 0) { [A]::Click($x, $y, $true); $null = Until 10 { [A]::Windows('#32768').Count -gt 0 }; $line += "; a second click: $([A]::Menu().Count) entries" }
    $rows.Add($line); Write-Host $line
    [A]::Keys(0x1B); Start-Sleep -Milliseconds 400; $null = [A]::PostMessage($h, 16, [IntPtr]::Zero, [IntPtr]::Zero); $null = Until 8 { [A]::Windows('RustExplorer').Count -eq 0 }
    foreach ($w in [A]::Windows('CabinetWClass')) { $null = [A]::PostMessage($w, 16, [IntPtr]::Zero, [IntPtr]::Zero) }; Start-Sleep 1
}
Write-Host "::notice title=short menu, build $env:BUILD::without a menu: $none of 16%0A$($rows -join '%0A')"
