# Questions to Windows, on a throwaway machine: what a lookup of the DNS cache looks like, what a standard account hears about a
# task it may not read, and what MpCmdRun says when Defender finds something.
param([string]$Part)
$ErrorActionPreference = 'Continue'
function Say($title, $lines) { $t = (@($lines) | ForEach-Object { "$_" }) -join "`n"; Write-Host "== $title`n$t"; $t = $t.Substring(0, [Math]::Min($t.Length, 3500)); Write-Host "::notice title=$title::$($t -replace '%', '%25' -replace "`r?`n", '%0A')" }

if ($Part -eq 'dns') {
    $log = 'Microsoft-Windows-DNS-Client/Operational'
    wevtutil sl $log /e:true /q:true; Start-Sleep 2
    Add-Type @'
using System; using System.Runtime.InteropServices;
public static class D { [DllImport("dnsapi.dll", CharSet = CharSet.Unicode)] public static extern int DnsQuery_W(string n, ushort t, uint o, IntPtr x, out IntPtr r, IntPtr y); public static int Ask(string n, uint o) { IntPtr r; return DnsQuery_W(n, 1, o, IntPtr.Zero, out r, IntPtr.Zero); } }
'@
    function Last { $e = Get-WinEvent -LogName $log -MaxEvents 1 -ErrorAction SilentlyContinue; if ($e) { $e.RecordId } else { 0 } }
    function Stage($name, $what) {
        $from = Last; $out = & $what; Start-Sleep 3
        $ev = @(Get-WinEvent -LogName $log -FilterXPath "*[System[(EventID=3008) and (EventRecordID>$from)]]" -ErrorAction SilentlyContinue)
        $rows = $ev | ForEach-Object { $x = ([xml]$_.ToXml()).Event; $d = @{}; $x.EventData.Data | ForEach-Object { $d[$_.Name] = $_.'#text' }
            $p = Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue
            [pscustomobject]@{ o = '0x{0:x}' -f [uint64]$d.QueryOptions; s = $d.QueryStatus; p = "$($p.ProcessName)"; n = $d.QueryName } }
        $g = $rows | Group-Object o, s, p | Sort-Object Count -Descending | Select-Object -First 14 | ForEach-Object { "$($_.Count) x options,status,program = $($_.Name)  e.g. $($_.Group[0].n)" }
        Say "dns: $name" (@("$($ev.Count) events $out") + $g)
    }
    Stage 'ordinary, asked twice' { foreach ($i in 1, 2) { $null = [Net.Dns]::GetHostAddresses('www.example.com'); $null = Resolve-DnsName 'www.example.org'; curl.exe -s -o NUL https://www.iana.org; ping.exe -n 1 www.icann.org | Out-Null; $w = New-Object -ComObject WinHttp.WinHttpRequest.5.1; $w.Open('GET', 'https://www.ietf.org', $false); try { $w.Send() } catch { }; Start-Sleep 1 } }
    Stage 'Windows by itself for 40 s' { Start-Sleep 40 }
    Stage 'ipconfig /displaydns' { ipconfig /displaydns | Out-Null }
    Stage 'Get-DnsClientCache' { "names: $(@(Get-DnsClientCache).Count)" }
    Stage 'DnsQuery 0x10, 0x18, 0x110, 0x8' { "answers: " + (@(0x10, 0x18, 0x110, 0x8 | ForEach-Object { [D]::Ask('www.example.com', $_) }) -join ', ') }
}

if ($Part -eq 'task') {
    $s = New-Object -ComObject Schedule.Service; $s.Connect(); $root = $s.GetFolder('\'); $sd = 'D:P(A;;FA;;;SY)(A;;FA;;;BA)'
    $xml = '<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task"><Triggers><TimeTrigger><StartBoundary>2035-01-01T00:00:00</StartBoundary></TimeTrigger></Triggers><Principals><Principal id="A"><UserId>S-1-5-18</UserId><RunLevel>HighestAvailable</RunLevel></Principal></Principals><Actions Context="A"><Exec><Command>C:\Windows\System32\where.exe</Command></Exec></Actions></Task>'
    $null = $root.RegisterTask('winy-plain', $xml, 6, $null, $null, 5, $null)
    $null = $root.RegisterTask('winy-hidden', $xml, 6, $null, $null, 5, $sd)
    $f = $root.CreateFolder('winy-closed', $sd); $null = $f.RegisterTask('inside', $xml, 6, $null, $null, 5, $null)
    $f = $root.CreateFolder('winy-open', $null); $null = $f.RegisterTask('hidden', $xml, 6, $null, $null, 5, $sd)
    $dir = 'C:\Users\Public\winy-probe'; $null = New-Item -ItemType Directory $dir -Force; icacls $dir /grant '*S-1-1-0:(OI)(CI)F' | Out-Null
    @'
$o = @("who: $(whoami)", "admin: $(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators'))")
$s = New-Object -ComObject Schedule.Service; $s.Connect()
function Names($f) { try { @($s.GetFolder($f).GetTasks(1) | ForEach-Object { $_.Name }) -join ', ' } catch { 'error 0x{0:x}' -f $_.Exception.InnerException.HResult + ' ' + ('0x{0:x}' -f $_.Exception.HResult) } }
foreach ($f in '\', '\winy-closed', '\winy-open') { $o += "tasks in ${f}: $(Names $f)" }
$o += "folders: $(@($s.GetFolder('\').GetFolders(0) | ForEach-Object { $_.Name }) -join ', ')"
foreach ($t in '\winy-plain', '\winy-hidden', '\winy-closed\inside', '\winy-open\hidden', '\not-there', '\no-folder\x') {
  try { $x = $s.GetFolder('\').GetTask($t); $o += "${t}: found, enabled $($x.Enabled)" } catch { $e = $_.Exception; while ($e.InnerException) { $e = $e.InnerException }; $o += ("${t}: 0x{0:x} {1}" -f $e.HResult, $e.Message.Trim()) }
  $o += "   in the registry: $(Test-Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\TaskCache\Tree$t"); file: $(Test-Path "C:\Windows\System32\Tasks$t")"
}
$e = wevtutil qe 'Microsoft-Windows-Windows Defender/Operational' /c:1 /rd:true /f:text 2>&1; $o += "Defender's log: exit $LASTEXITCODE, $(@($e)[0])"
try { $m = Get-WmiObject -Namespace root\Microsoft\Windows\Defender MSFT_MpComputerStatus -ErrorAction Stop; $o += "FullScanEndTime '$($m.FullScanEndTime)', QuickScanEndTime '$($m.QuickScanEndTime)', FullScanAge $($m.FullScanAge)" } catch { $o += "status: $_" }
$p = Start-Process "$env:ProgramFiles\Windows Defender\MpCmdRun.exe" '-Scan -ScanType 3 -File C:\Users\Public\winy-probe' -PassThru -Wait -WindowStyle Hidden; $o += "a folder scan without administrator rights: exit $($p.ExitCode)"
$o | Set-Content C:\Users\Public\winy-probe\out.txt
'@ | Set-Content "$dir\ask.ps1"
    $pw = 'Winy-' + [guid]::NewGuid().ToString('N').Substring(0, 16) + '!a1'; $sec = ConvertTo-SecureString $pw -AsPlainText -Force
    $null = New-LocalUser 'winyprobe' -Password $sec; Add-LocalGroupMember -SID 'S-1-5-32-545' -Member 'winyprobe' -ErrorAction SilentlyContinue
    try { $p = Start-Process powershell.exe "-NoProfile -ExecutionPolicy Bypass -File $dir\ask.ps1" -Credential (New-Object pscredential "$env:COMPUTERNAME\winyprobe", $sec) -WorkingDirectory $dir -PassThru; $null = $p.WaitForExit(150000) } catch { Say 'task: start' "$_" }
    Say 'task: what a standard account sees' (Get-Content "$dir\out.txt" -ErrorAction SilentlyContinue)
}

if ($Part -eq 'scan') {
    $mp = "$env:ProgramFiles\Windows Defender\MpCmdRun.exe"; $log = 'Microsoft-Windows-Windows Defender/Operational'
    $w = Get-WmiObject -Namespace root\Microsoft\Windows\Defender MSFT_MpComputerStatus; Say 'scan: before' "FullScanEndTime '$($w.FullScanEndTime)', QuickScanEndTime '$($w.QuickScanEndTime)', FullScanAge $($w.FullScanAge), antivirus on: $($w.AntivirusEnabled), real time: $($w.RealTimeProtectionEnabled)"
    Set-MpPreference -DisableRealtimeMonitoring $true; @((Get-MpPreference).ExclusionPath) | Where-Object { $_ } | ForEach-Object { Remove-MpPreference -ExclusionPath $_ }; Start-Sleep 3
    $dir = 'C:\winy-scan'; $null = New-Item -ItemType Directory $dir -Force; 'nothing' | Set-Content "$dir\a.txt"
    function Scan($name, $how, $limit) {
        $from = (Get-WinEvent -LogName $log -MaxEvents 1).RecordId; $t = [Diagnostics.Stopwatch]::StartNew()
        $p = Start-Process $mp "-Scan $how" -PassThru -WindowStyle Hidden -RedirectStandardOutput "$env:TEMP\scan.txt"; $null = $p.Handle; $done = $p.WaitForExit($limit * 1000)
        $code = if ($done) { $p.ExitCode } else { "still running after $limit s" }; $took = [int]$t.Elapsed.TotalSeconds
        $at = @(); foreach ($i in 1..4) { Start-Sleep 2; $at += @(Get-WinEvent -LogName $log -FilterXPath "*[System[EventRecordID>$from]]" -ErrorAction SilentlyContinue).Count }
        $ev = @(Get-WinEvent -LogName $log -FilterXPath "*[System[EventRecordID>$from]]" -ErrorAction SilentlyContinue | Sort-Object RecordId | ForEach-Object { "$($_.Id) $($_.TimeCreated.ToString('HH:mm:ss')) $((($_.Message -split "`r?`n") | Where-Object { $_ -match 'Scan Type|Scan Parameters|Name:|Detection ID|Action:|Error' } | ForEach-Object { $_.Trim() }) -join '; ')" })
        Say "scan: $name" (@("exit $code after $took s; events after 2, 4, 6, 8 s: $($at -join ', ')", ((Get-Content "$env:TEMP\scan.txt" -ErrorAction SilentlyContinue) -join ' | ')) + $ev)
    }
    Scan 'a clean folder' "-ScanType 3 -File $dir" 90
    # the harmless text that every antivirus reports, in two halves so that this script is not reported itself
    [IO.File]::WriteAllText("$dir\test.com", 'X5O!P%@AP[4\PZX54(P^)7CC)7}$EIC' + 'AR-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*')
    Scan 'with the test file' "-ScanType 3 -File $dir" 90; Say 'scan: the file afterwards' "there: $(Test-Path "$dir\test.com")"
    Scan 'the same again' "-ScanType 3 -File $dir" 90
    [IO.File]::WriteAllText("$dir\test.com", 'X5O!P%@AP[4\PZX54(P^)7CC)7}$EIC' + 'AR-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*')
    Scan 'found, but nothing is done' "-ScanType 3 -File $dir -DisableRemediation" 90
    Scan 'quick' '-ScanType 1' 240
}
