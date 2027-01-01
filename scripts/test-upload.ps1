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
  public static volatile string Drag = "", Ended = "it did not begin";
  public static void Source() { var t = new Thread(() => { var w = new Form { Text = "source", TopMost = true, FormBorderStyle = FormBorderStyle.None, StartPosition = FormStartPosition.Manual, Left = 0, Top = 0, Width = 120, Height = 90, BackColor = System.Drawing.Color.Orange, ShowInTaskbar = false };
    w.MouseDown += (s, e) => { Ended = "it goes on"; Ended = "" + w.DoDragDrop(new DataObject(DataFormats.FileDrop, new[] { Drag }), DragDropEffects.Copy); }; Application.Run(w); }); t.SetApartmentState(ApartmentState.STA); t.IsBackground = true; t.Start(); }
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
  delegate bool Each(IntPtr h, IntPtr l); [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, Each f, IntPtr l);
  // what the window in front says: its fields, texts and buttons
  public static string Says() { var all = new List<string>(); EnumChildWindows(GetForegroundWindow(), (h, l) => { var c = new StringBuilder(80); GetClassName(h, c, 80); var k = c.ToString();
      if (k == "Edit" || k == "Static" || k == "Button" || k == "DirectUIHWND") { var t = new StringBuilder(300); IntPtr r; SendMessageTimeout(h, 0x0D, (IntPtr)300, t, 2, 500, out r); if (t.Length > 0) all.Add(k + " '" + t + "'"); } return true; }, IntPtr.Zero);
    return string.Join(", ", all); }
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p); [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(System.Drawing.Point p); [DllImport("user32.dll")] static extern short GetAsyncKeyState(int k);
  static string Name(IntPtr h) { if (h == IntPtr.Zero) return "nothing"; var c = new StringBuilder(80); GetClassName(h, c, 80); var t = new StringBuilder(200); GetWindowText(h, t, 200); uint p; GetWindowThreadProcessId(h, out p); var n = "?"; try { n = System.Diagnostics.Process.GetProcessById((int)p).ProcessName; } catch { } return c + " '" + t + "' of " + n; }
  // what the screen looks like when something did not happen
  public static string State() { return "in front " + Name(GetForegroundWindow()) + ", under the pointer " + Name(WindowFromPoint(Cursor.Position)) + ", button down " + (GetAsyncKeyState(1) < 0); }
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
    $opened = $t.ElapsedMilliseconds; if ($focus -ne 'Edit') { $times.Add("no dialog: $([T]::State())") }; Start-Sleep 1
    # the first dialog of a new machine can lose letters (of C:\Pribadi\foto.txt came c:\Prib) and stays open then: nobody was asked yet
    $r = ''; $again = ''
    foreach ($try in 1..4) {
        [Windows.Forms.SendKeys]::SendWait($file); Start-Sleep 1; [Windows.Forms.SendKeys]::SendWait('{ENTER}'); $t.Restart()
        do { Start-Sleep -Milliseconds 200; $r = "$r $([T]::Take())".Trim() } while ($r -notmatch 'GOT' -and $t.Elapsed.TotalSeconds -lt 8)
        if ($r -match 'GOT' -or [T]::Front() -ne $dialog) { break }
        $again += " (still open, keys go to '$([T]::Focus())': $([T]::Says()))"
        if ([T]::Focus() -eq 'Button') { [Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep 1 } # it says something
        if ([T]::Front() -eq $dialog) { [Windows.Forms.SendKeys]::SendWait('^a') }
    }
    if ($r -notmatch 'GOT' -and [T]::Front() -eq $dialog) { $r = "$r STILL OPEN" }
    $times.Add("$(Split-Path -Leaf $file): '$dialog' after $opened ms, typed into '$focus'$again, answer after $($t.ElapsedMilliseconds) ms: $r")
    Write-Host "    $($times[$times.Count - 1])"; $r
}
function Drop($file) {
    [T]::Drag = $file; [T]::Ended = 'it did not begin'; $null = [T]::Take(); [T]::Pull(550, 450); Start-Sleep 5
    $r = [T]::Take()
    $times.Add("dragged $(Split-Path -Leaf $file): $r$(if ($r -notmatch 'GOT') { "; the drag ended with '$([T]::Ended)', $([T]::State())" })")
    Write-Host "    $($times[$times.Count - 1])"; $r
}

Write-Host '== a page on the internet'
Open-Page 'unggah.test'
$r = Pick "$x\foto.txt"; Check ($r -match 'GOT foto.txt foto keluarga') "an own file goes through the dialog: $r"; Leave-Dialogs
$r = Pick "$o\2026\kontrak.txt"; Check ($r -match 'click' -and $r -notmatch 'GOT|rahasia|STILL OPEN') "an office document does not: $r"; Leave-Dialogs
$r = Pick "$x\salinan.txt"; Check ($r -match 'click' -and $r -notmatch 'GOT|rahasia|STILL OPEN') "nor its copy elsewhere: $r"; Leave-Dialogs
$r = Drop "$x\foto.txt"; Check ($r -match 'GOT foto.txt foto keluarga') "an own file can be dragged: $r"; Leave-Dialogs
$r = Drop "$o\2026\kontrak.txt"; Check ($r -notmatch 'GOT|rahasia') "an office document cannot: $r"; Leave-Dialogs
$r = Pick "$x\foto.txt"; Check ($r -match 'GOT foto.txt') "and own files still go: $r"; Leave-Dialogs

Write-Host '== the site of the office'
Open-Page 'berkas.kantor.test'
$r = Pick "$o\2026\kontrak.txt"; Check ($r -match 'GOT kontrak.txt rahasia kantor') "it may have the document: $r"; Leave-Dialogs

Write-Host '== without Winy'
Get-Process $barName, reshell, winy-shell -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
Check (-not (& $pipes)) 'nobody answers'
Open-Page 'unggah.test'
$r = Pick "$x\foto.txt"; $t = Texts
$asks = @($t | Where-Object { $_ -match 'Winy|DLP|allow|upload' } | Select-Object -Unique -First 8) -join ' | '
Check ($r -match 'GOT foto.txt' -or $asks -match 'Winy|allow') "an own file is not refused, the browser asks: $r; $asks"
[Windows.Forms.SendKeys]::SendWait('{TAB}{ENTER}'); Start-Sleep 2; Write-Host "    after an answer: $([T]::Take())"
Get-Process firefox -ErrorAction SilentlyContinue | Stop-Process -Force

Write-Host '== off'
Check ((Winy "$home_\Winy.exe" 'lend', 'off') -eq 0) $said
Check (-not (Test-Path $policy) -and -not (Test-Path 'HKLM:\SOFTWARE\Policies\Mozilla')) 'Firefox is as before'
Write-Host "::notice title=times of the uploads::$($times -join '%0A')"
Finish 'office documents and uploads'
