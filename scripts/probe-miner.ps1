# Two questions after test-miner.ps1: how long Defender takes until an exclusion is out of its list, and where the page has its rows.
param([string]$Part)
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=probe::$_ (line $($_.InvocationInfo.ScriptLineNumber))"; exit 1 }
. "$PSScriptRoot\test-lib.ps1"
function Say($title, $lines) { $t = (@($lines) | ForEach-Object { "$_" }) -join "`n"; Write-Host "== $title`n$t"; Write-Host "::notice title=$title::$($t -replace '%', '%25' -replace "`r?`n", '%0A')" }
$key = 'HKLM:\SOFTWARE\Microsoft\Windows Defender\Exclusions\Processes'

if ($Part -eq 'defender') {
    Set-MpPreference -DisableRealtimeMonitoring $false -ErrorAction SilentlyContinue
    $set = "$root\payload\winy-settings.exe"; $out = @()
    function In-Registry($n) { (Get-Item $key -ErrorAction SilentlyContinue).Property -contains $n }
    function Gone($n, $t) { $r = $null; $m = $null; while ($t.Elapsed.TotalSeconds -lt 15 -and ($null -eq $r -or $null -eq $m)) { if ($null -eq $r -and -not (In-Registry $n)) { $r = $t.ElapsedMilliseconds }; if ($null -eq $m -and @((Get-MpPreference).ExclusionProcess) -notcontains $n) { $m = $t.ElapsedMilliseconds }; Start-Sleep -Milliseconds 20 }; "gone from the registry after $r ms, from Get-MpPreference after $m ms" }
    foreach ($i in 1..4) {
        Add-MpPreference -ExclusionProcess 'powershell.exe'; Start-Sleep 2; $was = In-Registry 'powershell.exe'
        $t = [Diagnostics.Stopwatch]::StartNew()
        $a = Invoke-CimMethod -Namespace root/Microsoft/Windows/Defender -ClassName MSFT_MpPreference -MethodName Remove -Arguments @{ ExclusionProcess = [string[]]@('powershell.exe') }
        $ms = $t.ElapsedMilliseconds; $out += "Windows' own call ${i}: there before $was, answer $($a.ReturnValue) after $ms ms, $(Gone 'powershell.exe' $t)"
    }
    foreach ($i in 1..4) {
        Add-MpPreference -ExclusionProcess 'powershell.exe'; Start-Sleep 2; $was = In-Registry 'powershell.exe'
        $t = [Diagnostics.Stopwatch]::StartNew(); $p = Start-Process $set '--sec', 'excl-rm', 'process', 'powershell.exe' -PassThru -Wait
        $ms = $t.ElapsedMilliseconds; $out += "Winy's call ${i}: there before $was, exit $($p.ExitCode) after $ms ms, $(Gone 'powershell.exe' $t)"
    }
    Say 'defender' $out
}

if ($Part -eq 'page') {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $src = [IO.File]::ReadAllText("$PSScriptRoot\test-miner.ps1"); $from = $src.IndexOf("Add-Type @'"); $to = $src.IndexOf("'@", $from) + 2
    Invoke-Expression $src.Substring($from, $to - $from); $null = [M]::SetProcessDPIAware()
    function Until($seconds, $what) { $t = [Diagnostics.Stopwatch]::StartNew(); while (-not (& $what) -and $t.Elapsed.TotalSeconds -lt $seconds) { Start-Sleep -Milliseconds 250 }; [bool](& $what) }
    foreach ($what in 'topbar', 'rust-settings') { if ((Winy $new 'install', $what, '--yes') -ne 0) { throw $said } }
    Start-Sleep 20
    $dir = "$env:APPDATA\winy-test"; $null = New-Item -ItemType Directory $dir -Force; Copy-Item "$env:windir\System32\where.exe" "$dir\up.exe" -Force; $up = "$dir\up.exe"; $task = '\winy-test\Updater'
    $who = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -RunLevel Highest -LogonType Interactive
    $null = Register-ScheduledTask -TaskPath '\winy-test\' -TaskName 'Updater' -Principal $who -Action (New-ScheduledTaskAction -Execute $up) -Trigger (New-ScheduledTaskTrigger -Once -At (Get-Date).AddDays(1) -RepetitionInterval (New-TimeSpan -Minutes 3))
    $list = "$env:APPDATA\Winy\notices.txt"; $null = New-Item -ItemType Directory "$env:APPDATA\Winy" -Force
    [IO.File]::WriteAllText($list, (('1798800000000', '2027-01-01 08:31', 'mismatch', $task, $up, $up, 'Timed 3 admin', 'mismatch') -join "`t") + "`n")
    $settings = "$pf\winy-settings\winy-settings.exe"; $p = Start-Process $settings 'winy-notices' -PassThru
    $null = Until 20 { $p.Refresh(); $p.MainWindowHandle -ne 0 }; $w = $p.MainWindowHandle; $null = [M]::SetForegroundWindow($w); Start-Sleep 3
    $r = New-Object M+R; $null = [M]::GetWindowRect($w, [ref]$r)
    function Shot($name) {
        $b = New-Object Drawing.Bitmap ($r.r - $r.l), ($r.b - $r.t); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($r.l, $r.t, 0, 0, $b.Size)
        $s = New-Object Drawing.Bitmap $b, ([int]($b.Width * 0.62)), ([int]($b.Height * 0.62)); $m = New-Object IO.MemoryStream
        $e = New-Object Drawing.Imaging.EncoderParameters 1; $e.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), ([long]32)
        $s.Save($m, ([Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq 'image/jpeg' }), $e); Say "shot $name" ([Convert]::ToBase64String($m.ToArray()))
    }
    $x = [int]($r.l + ($r.r - $r.l) * 0.6); Shot 'opened'
    [M]::Wheel($x, [int](($r.t + $r.b) / 2), -40); Start-Sleep 2; $y = $r.b - 24 - [int](4.5 * 52); Shot 'bottom'
    [M]::Click($x, $y); Start-Sleep 1; Shot 'after the first click'
    [M]::Click($x, $y); Start-Sleep 6; Shot 'after the second click'
    Say 'page' "window $($r.r - $r.l) x $($r.b - $r.t), clicked at $($x - $r.l), $($y - $r.t); the task is $((Get-ScheduledTask -TaskPath '\winy-test\' -TaskName 'Updater').State); in front: '$([M]::Title([M]::GetForegroundWindow()))'; notices: $(@(Get-Content $list).Count)"
}
