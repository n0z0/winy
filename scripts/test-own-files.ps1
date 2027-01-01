# A program with administrator rights writes into the folder of the user, and that folder leads to one for administrators only: nothing may
# arrive there. Then the same with a real folder, where a file of an older version belongs to the administrators. Ask: runs one test.
param([scriptblock]$Ask)
$safe = "$env:ProgramFiles\winy-link-test"; $data = "$env:LOCALAPPDATA\winy-link-test"; $mine = $env:APPDATA
New-Item -ItemType Directory $safe, $data -Force | Out-Null
# a fixed list: with what Program Files hands down, the account of this test could have rights of its own here
$null = icacls $safe /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-32-545:(OI)(CI)RX'; $null = icacls $safe /setowner '*S-1-5-32-544'
Set-Content "$safe\kept.txt" 'untouched'; $null = icacls "$safe\kept.txt" /setowner '*S-1-5-32-544'
$null = cmd /c mklink /J "$data\Winy" "$safe"
if (-not (Test-Path "$data\Winy\kept.txt")) { throw 'the link does not lead there' }
try {
    $env:APPDATA = $data; $env:WINY_LINK = $safe
    & $Ask 'as_user::tests::live_a_link_does_not_lead_a_write_away' 'a folder that leads away'
    Write-Host "  there now: $((Get-ChildItem $safe).Name -join ', ')"
    $null = cmd /c rmdir "$data\Winy"; New-Item -ItemType Directory "$data\Winy" | Out-Null
    Set-Content "$data\Winy\kept.txt" 'old' -Encoding ASCII; $null = icacls "$data\Winy\kept.txt" /setowner '*S-1-5-32-544'
    & $Ask 'as_user::tests::live_the_own_folder_is_written_as_before' 'the real folder'
} finally { $env:APPDATA = $mine }
