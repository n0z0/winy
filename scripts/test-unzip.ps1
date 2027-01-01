# "Extract here" and "Extract to folder" in Winy Explorer, clicked as somebody does, on a throwaway machine with a real desktop: in the
# short menu, in Windows' long one and in an archive that is open. What was in the folder before must stay as it was.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=unzip::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Seen)%0A$(Install-Log 8)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class U {
  delegate bool Each(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetMenuString(IntPtr m, uint i, StringBuilder s, int n, uint f);
  [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr m);
  [DllImport("user32.dll")] static extern uint GetMenuItemID(IntPtr m, int i);
  [DllImport("user32.dll")] static extern bool GetMenuItemRect(IntPtr h, IntPtr m, uint i, out R r);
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
  public static int Owner(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return (int)p; }
  static string Name(IntPtr h) { var s = new StringBuilder(80); GetClassName(h, s, 80); return s.ToString(); }
  public static IntPtr[] Windows(string cls) { var v = new List<IntPtr>(); EnumWindows((h, l) => { if (Name(h) == cls && IsWindowVisible(h)) v.Add(h); return true; }, IntPtr.Zero); return v.ToArray(); }
  public static string Title(IntPtr h) { var s = new StringBuilder(400); GetWindowText(h, s, 400); return s.ToString(); }
  public static string Texts(IntPtr h) { var v = new List<string>(); EnumChildWindows(h, (c, l) => { v.Add(Title(c)); return true; }, IntPtr.Zero); return string.Join(" | ", v); }
  public static R Rect(IntPtr h) { R r; GetWindowRect(h, out r); return r; }
  public static void Click(int x, int y, bool right) { SetCursorPos(x, y); Thread.Sleep(250); mouse_event(right ? 8u : 2u, 0, 0, 0, IntPtr.Zero); Thread.Sleep(80); mouse_event(right ? 16u : 4u, 0, 0, 0, IntPtr.Zero); }
  public static void Key(params byte[] k) { foreach (var b in k) { keybd_event(b, 0, 0, IntPtr.Zero); Thread.Sleep(60); } Array.Reverse(k); foreach (var b in k) keybd_event(b, 0, 2, IntPtr.Zero); }
  // the line with this number in the open menu: its middle and its text
  public static object[] Line(uint id) { foreach (var h in Windows("#32768")) { var m = SendMessage(h, 0x1E1, IntPtr.Zero, IntPtr.Zero); int n = GetMenuItemCount(m);
    for (int i = 0; i < n; i++) if (GetMenuItemID(m, i) == id) { R r; var s = new StringBuilder(300); GetMenuString(m, (uint)i, s, 300, 0x400); if (GetMenuItemRect(IntPtr.Zero, m, (uint)i, out r)) return new object[] { (r.l + r.r) / 2, (r.t + r.b) / 2, s.ToString(), i }; } } return new object[0]; }
}
'@
$null = [U]::SetProcessDPIAware()
$exe = "$pf\winy-files\winy-files.exe"; $own = "$env:APPDATA\rust-explorer"; $root_ = 'C:\arsip'; $name = 'Foto & video'
$here = 0x9002; $into = 0x9024; $openHere = 65; $openInto = 66
New-Item -ItemType Directory $own -Force | Out-Null
function Until($seconds, $what) { $t = [Diagnostics.Stopwatch]::StartNew(); while (-not (& $what) -and $t.Elapsed.TotalSeconds -lt $seconds) { Start-Sleep -Milliseconds 200 }; [bool](& $what) }
function Seen { "folders: $(@([U]::Windows('RustExplorer') | ForEach-Object { [U]::Title($_) }) -join ', '); menus: $(@([U]::Windows('#32768')).Count); boxes: $(@([U]::Windows('#32770') | ForEach-Object { [U]::Texts($_) }) -join ' / '); in front: $([U]::Title([U]::GetForegroundWindow())); files: $(@(Get-ChildItem $script:at -Recurse -Name -ErrorAction SilentlyContinue) -join ', ')" }
function Close-All { [U]::Key(27); foreach ($h in [U]::Windows('RustExplorer')) { $null = [U]::PostMessage($h, 0x10, 0, 0) }; $null = Until 8 { @([U]::Windows('RustExplorer')).Count -eq 0 } }
# a new folder with the archive alone in it, from the internet
function New-Case($case) {
    $script:at = "$root_\$case"; $script:zip = "$at\$name.zip"; New-Item -ItemType Directory $at -Force | Out-Null
    $z = [IO.Compression.ZipFile]::Open($zip, 'Create')
    foreach ($n in 'catatan.txt', 'Foto/a.txt', 'Foto/dalam/b.txt') { $w = New-Object IO.StreamWriter ($z.CreateEntry($n).Open()); $w.Write("isi $n"); $w.Close() }
    $z.Dispose(); Set-Content $zip "[ZoneTransfer]`r`nZoneId=3`r`nHostUrl=https://example.com/rahasia" -Stream Zone.Identifier
}
function Open-Window($what) {
    Close-All; Start-Process $exe $what; $null = Until 25 { @([U]::Windows('RustExplorer')).Count -gt 0 }; Start-Sleep 2
    $script:h = [U]::Windows('RustExplorer')[0]; $null = [U]::ShowWindow($h, 9); $null = [U]::MoveWindow($h, 40, 20, 900, 700, $true)
    $null = [U]::SetWindowPos($h, -1, 0, 0, 0, 0, 3); Start-Sleep 1
}
function Menu-At($x, $y) { $r = [U]::Rect($h); [U]::Click($r.l + $x, $r.t + $y, $true); $null = Until 15 { @([U]::Windows('#32768')).Count -gt 0 }; Start-Sleep 1 }
function Pick($id) { $l = [U]::Line($id); if ($l.Count) { [U]::Click($l[0], $l[1], $false) } else { [U]::Key(27) } }
function Has($path, $text) { (Test-Path -LiteralPath "$at\$path") -and ((Get-Content -LiteralPath "$at\$path" -Raw) -replace '\s+$') -eq $text }
if ([U]::Title([U]::GetForegroundWindow()) -eq 'Microsoft account') { Stop-Process -Id ([U]::Owner([U]::GetForegroundWindow())) -Force; Start-Sleep 3 }
if ((Winy $new 'install', 'rust-explorer-app', '--yes') -ne 0) { throw $said }

Write-Host '== straight into the folder'
New-Case 'sini'; Open-Window "`"$at`""; Menu-At 330 125
$a = [U]::Line($here); $b = [U]::Line($into)
Check ($a.Count -and $a[2] -eq 'Extract here') "the menu offers it: $($a[2]); $(Seen)"
Check ($b.Count -and $b[2] -eq "Extract to folder $([char]0x201C)$name$([char]0x201D)") "and the folder, by its name: $($b[2])"
Check ($a.Count -and $a[3] -lt 4) "near the top, line $($a[3])"
Pick $here
Check (Until 20 { (Has 'catatan.txt' 'isi catatan.txt') -and (Has 'Foto\dalam\b.txt' 'isi Foto/dalam/b.txt') }) "one click and everything is there: $(Seen)"
Check (-not (Test-Path -LiteralPath "$at\$name")) 'no folder was made around it'
Check ((Get-Content -LiteralPath "$at\catatan.txt" -Stream Zone.Identifier -Raw) -match 'ZoneId=3' -and (Get-Content -LiteralPath "$at\Foto\a.txt" -Stream Zone.Identifier -Raw) -notmatch 'rahasia') 'it still counts as coming from the internet'
$null = Until 10 { @([U]::Windows('RxProgress')).Count -eq 0 }; Start-Sleep 1
[U]::Key(0x11, 0x5A) # Ctrl+Z
Check (Until 20 { -not (Test-Path "$at\catatan.txt") -and -not (Test-Path "$at\Foto") }) "Ctrl+Z takes it away again: $(Seen)"
Check (Test-Path -LiteralPath $zip) 'the archive stays'

Write-Host '== what is there is left alone'
New-Case 'ada'; New-Item -ItemType Directory "$at\Foto" | Out-Null; Set-Content "$at\Foto\lama.txt" 'lama' -NoNewline; Set-Content "$at\catatan.txt" 'punyaku' -NoNewline
Open-Window "/select,`"$zip`""; [U]::Key(0x5D); $null = Until 15 { @([U]::Windows('#32768')).Count -gt 0 }; Start-Sleep 1 # the menu key
Pick $here
Check (Until 20 { (Has 'catatan (2).txt' 'isi catatan.txt') -and (Has 'Foto (2)\a.txt' 'isi Foto/a.txt') }) "the new ones get a name of their own: $(Seen)"
Check ((Has 'catatan.txt' 'punyaku') -and (Has 'Foto\lama.txt' 'lama') -and @(Get-ChildItem "$at\Foto").Count -eq 1) 'the file and the folder from before are unchanged'

Write-Host '== into a folder with its name'
New-Case 'folder'; Open-Window "`"$at`""; Menu-At 330 125; Pick $into
Check (Until 20 { (Has "$name\catatan.txt" 'isi catatan.txt') -and (Has "$name\Foto\dalam\b.txt" 'isi Foto/dalam/b.txt') }) "all of it is in that folder: $(Seen)"
Check (@(Get-ChildItem $at).Count -eq 2) "and nothing beside it: $(Seen)"

Write-Host "== in Windows' long menu"
New-Case 'panjang'; Set-Content "$own\full-menu" 1; Open-Window "`"$at`""
foreach ($try in 1..3) { Menu-At 330 125; $b = [U]::Line($into); if ($b.Count) { break } }
Check ($b.Count -and $b[2] -match "$([char]0x201C)Foto && video$([char]0x201D)" -and $b[3] -lt 3) "it is at the top there too: $($b[2]), line $($b[3]); $(Seen)"
Pick $into
Check (Until 20 { Has "$name\catatan.txt" 'isi catatan.txt' }) "and does the same: $(Seen)"
Remove-Item "$own\full-menu"

Write-Host '== an archive that is open'
New-Case 'terbuka'; Open-Window "`"$zip`""; Menu-At 450 560
$a = [U]::Line($openHere); $b = [U]::Line($openInto)
Check ($a.Count -and $b.Count) "the empty space offers both: $($a[2]), $($b[2]); $(Seen)"
Pick $openHere
Check (Until 20 { (Has 'catatan.txt' 'isi catatan.txt') -and (Has 'Foto\a.txt' 'isi Foto/a.txt') }) "everything comes out next to the archive: $(Seen)"
Check (Until 10 { [U]::Title($h) -eq $at }) "the window goes to that folder: '$([U]::Title($h))'"

Write-Host '== a password'
New-Case 'sandi'; $bytes = [IO.File]::ReadAllBytes($zip) # the mark for "encrypted" in every header
for ($i = 0; $i -lt $bytes.Length - 10; $i++) { if ($bytes[$i] -eq 0x50 -and $bytes[$i + 1] -eq 0x4B) { if ($bytes[$i + 2] -eq 1) { $bytes[$i + 8] = $bytes[$i + 8] -bor 1 } elseif ($bytes[$i + 2] -eq 3) { $bytes[$i + 6] = $bytes[$i + 6] -bor 1 } } }
[IO.File]::WriteAllBytes($zip, $bytes); Open-Window "`"$at`""; Menu-At 330 125; Pick $into
function Said { @([U]::Windows('#32770') | Where-Object { [U]::Owner($_) -eq [U]::Owner($h) } | ForEach-Object { [U]::Texts($_) }) -join ' ' } # Windows has boxes of its own
$null = Until 20 { Said }; $box = Said
Check ($box -match 'protected by a password') "it says why it cannot: $box"
Check (@(Get-ChildItem $at).Count -eq 1) "and leaves nothing behind: $(Seen)"
[U]::Key(13); Start-Sleep 1; Close-All
Finish 'unpacking an archive with one click'
