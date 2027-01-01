# Three questions to Windows, before code relies on the answers. Nothing is installed.
$ErrorActionPreference = 'Continue'
$tmp = Join-Path $env:RUNNER_TEMP 'sign'; New-Item -ItemType Directory $tmp -Force | Out-Null
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class V {
  [StructLayout(LayoutKind.Sequential)] struct F { public uint cb; [MarshalAs(UnmanagedType.LPWStr)] public string path; public IntPtr h, known; }
  [StructLayout(LayoutKind.Sequential)] struct D { public uint cb; public IntPtr policy, sip; public uint ui, revoke, choice; public IntPtr file; public uint action; public IntPtr state, url; public uint flags, context; public IntPtr sig; }
  [DllImport("wintrust.dll")] static extern uint WinVerifyTrust(IntPtr w, ref Guid a, ref D d);
  public static string Ask(string path) { var f = new F { path = path }; f.cb = (uint)Marshal.SizeOf(f); var p = Marshal.AllocHGlobal(Marshal.SizeOf(f)); Marshal.StructureToPtr(f, p, false);
    var d = new D { ui = 2, choice = 1, file = p, action = 1, flags = 0x1000 | 0x10 }; d.cb = (uint)Marshal.SizeOf(d); var g = new Guid("00AAC56B-CD44-11d0-8CC2-00C04FC295EE");
    var t = System.Diagnostics.Stopwatch.StartNew(); uint rc = WinVerifyTrust(new IntPtr(-1), ref g, ref d); var ms = t.ElapsedMilliseconds; d.action = 2; WinVerifyTrust(new IntPtr(-1), ref g, ref d); return "0x" + rc.ToString("X8") + " in " + ms + " ms"; }
}
'@
# 1. an unsigned program with the certificate table of a signed one; a signed one changed afterwards; one cut short; the originals
function CertAt($b) { $pe = [BitConverter]::ToInt32($b, 0x3c); $opt = $pe + 24; $opt + $(if ([BitConverter]::ToUInt16($b, $opt) -eq 0x20b) { 112 } else { 96 }) + 32 }
$signed = (Get-Command pwsh).Source
$plain = "$tmp\plain.exe"; Invoke-WebRequest 'https://github.com/n0z0/winy/releases/latest/download/Winy.exe' -OutFile $plain -UseBasicParsing
$s = [IO.File]::ReadAllBytes($signed); $at = CertAt $s; $from = [BitConverter]::ToInt32($s, $at); $size = [BitConverter]::ToInt32($s, $at + 4)
$u = [IO.File]::ReadAllBytes($plain); $pad = (8 - $u.Length % 8) % 8
$copied = New-Object byte[] ($u.Length + $pad + $size); [Array]::Copy($u, $copied, $u.Length); [Array]::Copy($s, $from, $copied, $u.Length + $pad, $size)
$d = CertAt $u; [BitConverter]::GetBytes([int]($u.Length + $pad)).CopyTo($copied, $d); [BitConverter]::GetBytes($size).CopyTo($copied, $d + 4)
[IO.File]::WriteAllBytes("$tmp\copied.exe", $copied)
$changed = $s.Clone(); $changed[$from - 64] = $changed[$from - 64] -bxor 1; [IO.File]::WriteAllBytes("$tmp\changed.exe", $changed)
[IO.File]::WriteAllBytes("$tmp\cut.exe", $s[0..($from + $size / 2)])
$longer = New-Object byte[] ($s.Length + 64); $s.CopyTo($longer, 0); $longer[$s.Length + 8] = 7; [IO.File]::WriteAllBytes("$tmp\longer.exe", $longer)
$said = foreach ($f in $signed, $plain, "$tmp\copied.exe", "$tmp\changed.exe", "$tmp\cut.exe", "$tmp\longer.exe", "$env:windir\System32\notepad.exe", "$env:windir\explorer.exe") {
    "$(Split-Path -Leaf $f) ($([int]((Get-Item $f).Length / 1MB)) MB): $([V]::Ask($f)); again $([V]::Ask($f)); PowerShell: $((Get-AuthenticodeSignature $f).Status)" }
Write-Host "::notice title=signatures::$($said -join '%0A')"

# 2. Defender's exclusions in the registry, for an administrator
$mp = Get-MpComputerStatus -ErrorAction SilentlyContinue
$said = @("service $((Get-Service WinDefend -ErrorAction SilentlyContinue).Status), real time $($mp.RealTimeProtectionEnabled), tamper $($mp.IsTamperProtected), mode $($mp.AMRunningMode)")
Add-MpPreference -ExclusionPath "$tmp\out" -ExclusionProcess 'addinprocess.exe' -ExclusionExtension '.abc' -ErrorAction SilentlyContinue; $said += "added: $?"
Set-MpPreference -DisableRealtimeMonitoring $false -ErrorAction SilentlyContinue; Start-Sleep 5; $mp = Get-MpComputerStatus -ErrorAction SilentlyContinue; $said += "switched on: real time $($mp.RealTimeProtectionEnabled), mode $($mp.AMRunningMode)"
$p = Get-MpPreference -ErrorAction SilentlyContinue; $said += "Get-MpPreference: paths $($p.ExclusionPath -join ';') processes $($p.ExclusionProcess -join ';') types $($p.ExclusionExtension -join ';')"
foreach ($k in 'Paths', 'Processes', 'Extensions') { $said += "registry ${k}: $(try { (Get-Item "HKLM:\SOFTWARE\Microsoft\Windows Defender\Exclusions\$k" -ErrorAction Stop).GetValueNames() -join ';' } catch { $_.Exception.Message })" }
Write-Host "::notice title=exclusions, administrator::$($said -join '%0A')"

# 3. the same questions, and a task with the highest run level, without administrator rights
$task = New-ScheduledTaskAction -Execute "$env:windir\System32\whoami.exe"
$when = New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(30) -RepetitionInterval (New-TimeSpan -Minutes 3)
$who = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -RunLevel Highest -LogonType Interactive
Register-ScheduledTask -TaskName 'probe every 3 minutes' -Action $task -Trigger $when -Principal $who -Force | Out-Null
$ask = @'
$o = @("admin $(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators')), $((whoami /groups | Select-String 'Mandatory Label') -replace '\s+', ' ')")
$s = New-Object -ComObject Schedule.Service; $s.Connect(); $t = $s.GetFolder('\').GetTasks(1) | Where-Object { $_.Name -eq 'probe every 3 minutes' }
$o += "task seen $([bool]$t), xml $($t.Xml.Length), run level $($t.Definition.Principal.RunLevel), every $($t.Definition.Triggers | ForEach-Object { $_.Repetition.Interval })"
try { $t.Enabled = $false; $o += "switched off without rights: $(-not $t.Enabled)" } catch { $o += "switching off: $($_.Exception.Message)" }
$p = Get-MpPreference -ErrorAction SilentlyContinue; $o += "Get-MpPreference: $($p.ExclusionPath -join ';') | $($p.ExclusionProcess -join ';')"
try { $o += "registry: $((Get-Item 'HKLM:\SOFTWARE\Microsoft\Windows Defender\Exclusions\Processes' -ErrorAction Stop).GetValueNames() -join ';')" } catch { $o += "registry: $($_.Exception.Message)" }
$o -join '%0A' | Set-Content C:\Users\Public\answer.txt
'@
Set-Content C:\Users\Public\ask.ps1 $ask
Start-Process runas.exe '/trustlevel:0x20000 "powershell -NoProfile -ExecutionPolicy Bypass -File C:\Users\Public\ask.ps1"' 
for ($i = 0; $i -lt 60 -and -not (Test-Path C:\Users\Public\answer.txt); $i++) { Start-Sleep 1 }; Start-Sleep 1
Write-Host "::notice title=without rights::$(Get-Content C:\Users\Public\answer.txt -Raw -ErrorAction SilentlyContinue)"
