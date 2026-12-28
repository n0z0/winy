# The mark for lending on the bar says what it is when the pointer rests on it, on a throwaway machine with a real desktop. Up to
# v0.8.42 the bar took itself for the preview window of the mark's program and said nothing.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=hover::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$($bad -join '%0A')%0A$(Install-Log 10)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
Add-Type -ReferencedAssemblies System, System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Text;
public static class H {
  delegate bool Each(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  public static void Move(int x, int y) { SetCursorPos(x, y); mouse_event(1, 1, 0, 0, IntPtr.Zero); }
  // the windows of a program that are to be seen: class and place
  public static string Of(int pid) { var o = new StringBuilder(); EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid && IsWindowVisible(h)) { var s = new StringBuilder(80); GetClassName(h, s, 80); R r; GetWindowRect(h, out r); o.Append(s + " " + r.l + "," + r.t + "," + r.r + "," + r.b + "; "); } return true; }, IntPtr.Zero); return o.ToString(); }
  // the middle of the mark: its teal, in the lowest part of the screen
  public static int[] Mark(int w, int h, string file) { using (var b = new Bitmap(w, 60)) { using (var g = Graphics.FromImage(b)) g.CopyFromScreen(0, h - 60, 0, 0, b.Size); b.Save(file); long x = 0, y = 0, n = 0;
    for (int i = 0; i < w; i++) for (int j = 0; j < 60; j++) { var c = b.GetPixel(i, j); if (Math.Abs(c.R - 15) < 14 && Math.Abs(c.G - 118) < 14 && Math.Abs(c.B - 110) < 14) { x += i; y += j; n++; } }
    return n < 20 ? new int[] { 0, 0, (int)n } : new int[] { (int)(x / n), h - 60 + (int)(y / n), (int)n }; } }
}
'@
Add-Type -AssemblyName System.Windows.Forms
$null = [H]::SetProcessDPIAware()
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$folder = 'C:\Dokumen Kantor'; New-Item -ItemType Directory $folder -Force | Out-Null
function Look($what) {
    $bar = Get-Process topbar -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $bar) { throw "${what}: the bar does not run" }
    [H]::Move(200, 200); Start-Sleep 2
    $mark = [H]::Mark($screen.Width, $screen.Height, "$tmp\bar.png"); $before = [H]::Of($bar.Id)
    [H]::Move($mark[0], $mark[1]); Start-Sleep 2
    $after = [H]::Of($bar.Id); [H]::Move(200, 200); Start-Sleep 2
    $gone = [H]::Of($bar.Id)
    Write-Host "::notice title=$what::mark at $($mark -join ',') on $($screen.Width)x$($screen.Height)%0Abefore: $before%0Aon it: $after%0Aafterwards: $gone"
    @{ found = $mark[0] -gt 0; tip = $after -match 'topbar_tip' -and $before -notmatch 'topbar_tip'; gone = $gone -notmatch 'topbar_tip' }
}
$old = "$tmp\old.exe"; Invoke-WebRequest "$releases/download/v0.8.42/Winy.exe" -OutFile $old -UseBasicParsing
Check ((Winy $old 'install', 'topbar', '--yes') -eq 0) "v0.8.42 is installed: $said"
Check ((Winy $old 'lend', 'on', "`"$folder`"") -eq 0) "the folder is named: $said"
Start-Sleep 8
$was = Look 'v0.8.42'
Check $was.found 'the mark is on the bar'
Check (-not $was.tip) 'v0.8.42 says nothing: the test sees the fault'
Check ((Winy $new 'update', 'topbar', '--yes') -eq 0) "the new bar: $said"
Start-Sleep 8
$is = Look 'now'
Check $is.found 'the mark is on the new bar'
Check $is.tip 'it says what it is'
Check $is.gone 'and stops when the pointer goes'
$null = Winy $new 'lend', 'off'
Finish 'hover'
