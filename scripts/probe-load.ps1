# Office documents and pages on the internet, on a throwaway machine with a real Firefox and the real taskbar: a file from the office
# folder and a copy of it do not reach the page, any other file does, by the file dialog and by dragging. Without Winy the browser asks.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=upload::$_ (line $($_.InvocationInfo.ScriptLineNumber))%0A$(Install-Log 25)"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
$o, $x = 'C:\Dokumen Kantor', 'C:\Pribadi'
New-Item -ItemType Directory "$o\2026", $x -Force | Out-Null
Set-Content "$o\2026\kontrak.txt" 'rahasia kantor'; Set-Content "$x\foto.txt" 'foto keluarga'; Copy-Item "$o\2026\kontrak.txt" "$x\salinan.txt"
Add-Content "$env:SystemRoot\System32\drivers\etc\hosts" "`r`n127.0.0.1 unggah.test`r`n127.0.0.1 berkas.kantor.test"

Add-Type -ReferencedAssemblies System, System.Windows.Forms, System.Drawing @'
using System; using System.Collections.Generic; using System.Net; using System.Runtime.InteropServices; using System.Text; using System.Threading; using System.Windows.Forms;
public static class T {
  static readonly List<string> log = new List<string>();
  public static string Take() { lock (log) { var s = string.Join(" // ", log); log.Clear(); return s; } }
  // a page that tells what files it was given
  public static void Web() {
    var h = new HttpListener(); h.Prefixes.Add("http://+:8123/"); h.Start();
    var t = new Thread(() => { while (true) { var c = h.GetContext(); var u = c.Request.RawUrl; if (u.StartsWith("/js?")) lock (log) log.Add(Uri.UnescapeDataString(u.Substring(4)));
      var page = "<title>probe page</title><body style='margin:0'><input type=file id=f style='width:98vw;height:94vh;font-size:40px;background:#dde'><script>const f=document.getElementById('f');const say=s=>fetch('/js?'+encodeURIComponent(s));onload=()=>say('loaded '+location.host);f.onclick=()=>say('click');f.oncancel=()=>say('cancel');f.ondrop=()=>say('drop');f.onchange=async()=>{const x=f.files[0];if(!x){say('nothing');return}let t;try{t=await x.text()}catch(e){t='ERR '+e}say('GOT '+x.name+' '+t.trim());f.value=''}</script>";
      var d = Encoding.UTF8.GetBytes(u == "/" ? page : "ok"); c.Response.ContentType = "text/html"; try { c.Response.OutputStream.Write(d, 0, d.Length); c.Response.Close(); } catch { } } }); t.IsBackground = true; t.Start(); }
  // a window in the corner; pressing on it starts to drag the file
  public static volatile string Drag = "";
  public static void Source() { var t = new Thread(() => { var w = new Form { Text = "source", TopMost = true, FormBorderStyle = FormBorderStyle.None, StartPosition = FormStartPosition.Manual, Left = 0, Top = 0, Width = 120, Height = 90, BackColor = System.Drawing.Color.Orange, ShowInTaskbar = false };
    w.MouseDown += (s, e) => w.DoDragDrop(new DataObject(DataFormats.FileDrop, new[] { Drag }), DragDropEffects.Copy); Application.Run(w); }); t.SetApartmentState(ApartmentState.STA); t.IsBackground = true; t.Start(); }
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool r);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  public static string Front() { var s = new StringBuilder(300); GetWindowText(GetForegroundWindow(), s, 300); return s.ToString(); }
  [StructLayout(LayoutKind.Sequential)] struct G { public int size, flags; public IntPtr active, focus, capture, menu, move, caret; public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread, ref G g);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  // what gets the typing in the window in front
  public static string Focus() { var g = new G(); g.size = Marshal.SizeOf(g); if (!GetGUIThreadInfo(0, ref g)) return ""; var s = new StringBuilder(80); GetClassName(g.focus, s, 80); return s.ToString(); }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, StringBuilder s, uint flags, uint ms, out IntPtr r);
  // what stands in the field that gets the typing
  public static string Field() { var g = new G(); g.size = Marshal.SizeOf(g); if (!GetGUIThreadInfo(0, ref g)) return ""; var s = new StringBuilder(400); IntPtr r; SendMessageTimeout(g.focus, 0x0D, (IntPtr)400, s, 2, 2000, out r); return s.ToString(); }
  delegate bool EP(IntPtr h, IntPtr l); [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, EP f, IntPtr l);
  public static string All() { var f = GetForegroundWindow(); var n = new StringBuilder(80); GetClassName(f, n, 80); var o = new List<string>(); o.Add(n.ToString());
    EnumChildWindows(f, (h, l) => { var c = new StringBuilder(80); GetClassName(h, c, 80); var k = c.ToString(); if (k == "Edit" || k == "Static" || k == "Button") { var t = new StringBuilder(300); IntPtr r; SendMessageTimeout(h, 0x0D, (IntPtr)300, t, 2, 500, out r); if (t.Length > 0) o.Add(k + " '" + t + "'"); } return true; }, IntPtr.Zero); return string.Join(", ", o); }
  public static void Click(int x, int y) { SetCursorPos(x, y); Thread.Sleep(150); mouse_event(2, 0, 0, 0, IntPtr.Zero); Thread.Sleep(80); mouse_event(4, 0, 0, 0, IntPtr.Zero); }
  public static void Pull(int x, int y) { SetCursorPos(50, 40); Thread.Sleep(200); mouse_event(2, 0, 0, 0, IntPtr.Zero); Thread.Sleep(300);
    for (int i = 1; i <= 20; i++) { SetCursorPos(50 + (x - 50) * i / 20, 40 + (y - 40) * i / 20); mouse_event(1, 1, 0, 0, IntPtr.Zero); Thread.Sleep(40); } Thread.Sleep(400); mouse_event(4, 0, 0, 0, IntPtr.Zero); }
}
'@
Add-Type -AssemblyName System.Windows.Forms, UIAutomationClient, UIAutomationTypes
[T]::Web(); [T]::Source()

Write-Host '== set up'
if ((Winy $new 'install', 'topbar', '--yes') -ne 0) { throw $said }
$policy = 'HKLM:\SOFTWARE\Policies\Mozilla\Firefox\ContentAnalysis'
Check (-not (Test-Path $policy)) 'without an office folder Firefox is left alone'
if ((Winy "$home_\Winy.exe" 'lend', 'on', "`"$o`"") -ne 0) { throw $said }
Check ((Get-ItemProperty $policy -ErrorAction SilentlyContinue).PipePathName -eq 'winy_office') 'Firefox is told to ask'
Check ((Winy "$home_\Winy.exe" 'lend', 'sites', 'kantor.test') -eq 0) "the site of the office: $said"
$bar = Get-Item "$pf\topbar\topbar.exe"; $barName = $bar.BaseName
Start-Sleep 5
if (-not (Get-Process $barName -ErrorAction SilentlyContinue)) { Start-Process $bar.FullName; Start-Sleep 6 }
$pipes = { [bool]([IO.Directory]::GetFiles('\\.\pipe\') -match 'winy_office') }
Check (& $pipes) "the taskbar ($barName) answers"

New-Item -ItemType Directory C:\prof -Force | Out-Null
'user_pref("browser.aboutwelcome.enabled", false); user_pref("datareporting.policy.dataSubmissionEnabled", false); user_pref("browser.shell.checkDefaultBrowser", false); user_pref("termsofuse.bypassNotification", true); user_pref("browser.fixup.domainsuffixwhitelist.test", true);' | Set-Content C:\prof\user.js
function Main { Get-Process firefox -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | Select-Object -First 1 }
function Open-Page($site) {
    Get-Process firefox -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
    $null = [T]::Take()
    Start-Process "$pf\Mozilla Firefox\firefox.exe" '-no-remote', '-profile', 'C:\prof', "http://${site}:8123/"
    $end = (Get-Date).AddSeconds(40); do { Start-Sleep 1; $w = Main } while ((-not $w -or $w.MainWindowTitle -notmatch 'probe page') -and (Get-Date) -lt $end)
    if (-not $w) { throw 'Firefox did not open' }
    $null = [T]::ShowWindow($w.MainWindowHandle, 9); $null = [T]::MoveWindow($w.MainWindowHandle, 130, 60, 850, 620, $true); $null = [T]::SetForegroundWindow($w.MainWindowHandle)
    Start-Sleep 3; Write-Host "    page: $([T]::Take())"
}
function Texts { try { $root = [Windows.Automation.AutomationElement]::FromHandle((Main).MainWindowHandle); @($root.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name } | Where-Object { $_ }) } catch { @() } }
function Leave-Dialogs { $null = [T]::SetForegroundWindow((Main).MainWindowHandle); Start-Sleep 1; [Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep 1; $null = [T]::Take() }
$times = [Collections.Generic.List[string]]::new()
function Pick($file) {
    $null = [T]::SetForegroundWindow((Main).MainWindowHandle); $null = [T]::Take(); [T]::Click(550, 450)
    # the first dialog of a new machine can take long: typing before it is there would be lost
    $t = [Diagnostics.Stopwatch]::StartNew()
    do { Start-Sleep -Milliseconds 200; $dialog = [T]::Front() } while (($dialog -eq '' -or $dialog -match 'probe page|Firefox') -and $t.Elapsed.TotalSeconds -lt 30)
    # its title is there before the field for the name takes the keys
    while (($focus = [T]::Focus()) -ne 'Edit' -and $t.Elapsed.TotalSeconds -lt 45) { Start-Sleep -Milliseconds 200 }
    $opened = $t.ElapsedMilliseconds; Start-Sleep 1
    # the first dialog of a new machine loses letters although the field has the keys: read it before Enter, and type again if need be
    $wrong = ''
    foreach ($try in 1..6) {
        [Windows.Forms.SendKeys]::SendWait($file); Start-Sleep 1; $field = [T]::Field(); if ($field -eq $file) { break }
        $wrong += " (the field had '$field')"; Start-Sleep 1; [Windows.Forms.SendKeys]::SendWait('^a')
    }
    [Windows.Forms.SendKeys]::SendWait('{ENTER}'); $t.Restart()
    $r = ''; do { Start-Sleep -Milliseconds 200; $r = "$r $([T]::Take())".Trim() } while ($r -notmatch 'GOT' -and $t.Elapsed.TotalSeconds -lt 8)
    $times.Add("$(Split-Path -Leaf $file): '$dialog' after $opened ms, typed into '$focus'$wrong, answer after $($t.ElapsedMilliseconds) ms: $r$(if ($r -notmatch 'GOT') { "; in front '$([T]::Front())', '$([T]::Focus())'" })")
    Write-Host "    $($times[$times.Count - 1])"; $r
}
function Drop($file) {
    [T]::Drag = $file; $null = [T]::Take(); [T]::Pull(550, 450); Start-Sleep 5
    $r = [T]::Take(); Write-Host "    dropped ${file}: $r"; $r
}


$load = [int]$env:LOAD; $out = [Collections.Generic.List[string]]::new()
$busy = @(); if ($load) { $busy = 1..$load | ForEach-Object { Start-Process powershell -WindowStyle Hidden -PassThru -ArgumentList '-NoProfile', '-Command', 'while ($true) { Get-ChildItem C:\Windows\System32 -Filter *.dll | Select-Object -First 400 | ForEach-Object { $null = [IO.File]::ReadAllBytes($_.FullName) } }' } }
Start-Sleep 3
foreach ($n in 1..8) {
    Open-Page 'unggah.test'; $file = "$x\foto.txt"
    $null = [T]::SetForegroundWindow((Main).MainWindowHandle); $null = [T]::Take(); [T]::Click(550, 450); $t = [Diagnostics.Stopwatch]::StartNew()
    do { Start-Sleep -Milliseconds 200; $dialog = [T]::Front() } while (($dialog -eq '' -or $dialog -match 'probe page|Firefox') -and $t.Elapsed.TotalSeconds -lt 30)
    while (($focus = [T]::Focus()) -ne 'Edit' -and $t.Elapsed.TotalSeconds -lt 45) { Start-Sleep -Milliseconds 200 }
    $opened = $t.ElapsedMilliseconds; Start-Sleep 1
    [Windows.Forms.SendKeys]::SendWait($file); Start-Sleep 1; $field = [T]::Field(); [Windows.Forms.SendKeys]::SendWait('{ENTER}'); $t.Restart()
    $r = ''; do { Start-Sleep -Milliseconds 200; $r = "$r $([T]::Take())".Trim() } while ($r -notmatch 'GOT' -and $t.Elapsed.TotalSeconds -lt 15)
    $good = $r -match 'GOT foto.txt'
    $line = "$n $(if ($good) { 'good' } else { 'BAD' }): '$dialog' after $opened ms, '$focus', field $(if ($field -eq $file) { 'right' } else { "WRONG '$field'" }), answer after $($t.ElapsedMilliseconds) ms: $r"
    if (-not $good) { $line += "; in front: $([T]::All())" }
    Write-Host "    $line"; $out.Add($line)
}
$busy | Stop-Process -Force -ErrorAction SilentlyContinue
Write-Host "::notice title=uploads with load $load::$($out -join '%0A')"
