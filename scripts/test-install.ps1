# The signature check of install.ps1, in the PowerShell that runs this: the examples of RFC 8032, spoiled ones, a real release.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=install.ps1::$_ (line $($_.InvocationInfo.ScriptLineNumber))"; exit 1 }
$root = Split-Path $PSScriptRoot
$tree = [Management.Automation.Language.Parser]::ParseFile("$root/install.ps1", [ref]$null, [ref]$null)
foreach ($name in 'Test-Ed25519', 'From-Hex') {
    $f = $tree.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name }.GetNewClosure(), $true)
    Invoke-Expression $f.Extent.Text
}
function Check($ok, $what) { if (-not $ok) { throw "WRONG: $what" }; Write-Host "ok  $what" }
$examples = @(
    @('d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a', '', 'e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b'),
    @('3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c', '72', '92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00'),
    @('fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025', 'af82', '6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a')
)
foreach ($e in $examples) { Check (Test-Ed25519 (From-Hex $e[1]) (From-Hex $e[2]) (From-Hex $e[0])) "RFC 8032 example, message '$($e[1])'" }
$key, $message, $signature = (From-Hex $examples[2][0]), (From-Hex $examples[2][1]), (From-Hex $examples[2][2])
foreach ($i in 0, 31, 32, 63) { $s = [byte[]]$signature.Clone(); $s[$i] = $s[$i] -bxor 1; Check (-not (Test-Ed25519 $message $s $key)) "refused: byte $i of the signature changed" }
Check (-not (Test-Ed25519 (From-Hex 'af83') $signature $key)) 'refused: another message'
Check (-not (Test-Ed25519 $message $signature (From-Hex $examples[1][0]))) 'refused: another key'
Check (-not (Test-Ed25519 $message (From-Hex 'zz') $key)) 'refused: not a signature'
Check (-not (Test-Ed25519 $message ([byte[]]::new(64)) $key)) 'refused: empty signature'
# the key in the script is the one of the repository
$pub = [IO.File]::ReadAllText("$root/update-key.pub").Trim()
Check ([IO.File]::ReadAllText("$root/install.ps1").Contains("'$pub'")) 'update-key.pub is the key in install.ps1'
$dir = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString('N')); New-Item -ItemType Directory $dir | Out-Null
foreach ($n in 'manifest.txt', 'manifest.sig') { Invoke-WebRequest "https://github.com/n0z0/winy/releases/download/v0.8.31/$n" -OutFile "$dir/$n" -UseBasicParsing }
$m, $s = [IO.File]::ReadAllBytes("$dir/manifest.txt"), (From-Hex ([IO.File]::ReadAllText("$dir/manifest.sig").Trim()))
$time = Measure-Command { $script:real = Test-Ed25519 $m $s (From-Hex $pub) }
Check $real ("the release v0.8.31, {0:N1} s" -f $time.TotalSeconds)
$m[30] = $m[30] -bxor 1
Check (-not (Test-Ed25519 $m $s (From-Hex $pub))) 'refused: one byte of its manifest changed'
Remove-Item $dir -Recurse
Write-Host "PowerShell $($PSVersionTable.PSVersion): OK"
