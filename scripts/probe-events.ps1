# Why an event of Winy is missing now and then: a source that was registered a moment ago, and a message written at once.
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class E {
  [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr RegisterEventSourceW(string server, string source);
  [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool ReportEventW(IntPtr h, ushort type, ushort cat, uint id, IntPtr sid, ushort n, uint size, string[] s, IntPtr data);
  [DllImport("advapi32.dll")] static extern bool DeregisterEventSource(IntPtr h);
  public static string Write(string source, string text) {
    var h = RegisterEventSourceW(null, source); if (h == IntPtr.Zero) return "no handle " + Marshal.GetLastWin32Error();
    var ok = ReportEventW(h, 2, 0, 9, IntPtr.Zero, 1, 0, new[] { text }, IntPtr.Zero); var e = Marshal.GetLastWin32Error(); DeregisterEventSource(h); return ok ? "ok" : "refused " + e; }
}
'@
$root = 'HKLM\SYSTEM\CurrentControlSet\Services\EventLog\Application'
function Found($name) { $e = @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = $name; Id = 9 } -ErrorAction SilentlyContinue); "$($e.Count)$(if ($e.Count -and $e[0].Message -ne "text of $name") { ' without its text' })" }
function Raw($name) { @(Get-WinEvent -LogName Application -MaxEvents 400 | Where-Object { $_.Properties.Count -and "$($_.Properties[0].Value)" -eq "text of $name" } | ForEach-Object { "$($_.ProviderName)/$($_.Id)" }) -join ',' }
$lines = [Collections.Generic.List[string]]::new()
foreach ($wait in 0, 0, 300, 2000) {
    $seen = @{}; $odd = @()
    foreach ($i in 1..25) {
        $name = "Probe$wait-$($lines.Count)-$i"
        $null = reg add "$root\$name" /v EventMessageFile /t REG_EXPAND_SZ /d '%SystemRoot%\System32\eventcreate.exe' /f
        $null = reg add "$root\$name" /v TypesSupported /t REG_DWORD /d 7 /f
        Start-Sleep -Milliseconds $wait
        $said = [E]::Write($name, "text of $name"); $now = Found $name; $late = $now; $t = [Diagnostics.Stopwatch]::StartNew()
        while ($late -ne '1' -and $t.Elapsed.TotalSeconds -lt 12) { Start-Sleep -Milliseconds 200; $late = Found $name }
        $key = "$said, at once $now, later $late"; $seen[$key] = 1 + $seen[$key]
        if ($now -ne '1') { $odd += "$([int]$t.Elapsed.TotalMilliseconds) ms, in the log as '$(Raw $name)'" }
    }
    $lines.Add("$wait ms after the source: $(($seen.GetEnumerator() | ForEach-Object { "$($_.Value)x $($_.Key)" }) -join '; ')$(if ($odd) { " [$($odd -join ' | ')]" })")
}
Write-Host "::notice title=events::$($lines -join '%0A')"
