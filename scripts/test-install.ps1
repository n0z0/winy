# The signature check of install.ps1, in the PowerShell that runs this: the examples of RFC 8032, spoiled ones, a real release.
$ErrorActionPreference = 'Stop'
trap { Write-Host "::error title=install.ps1::$_ (line $($_.InvocationInfo.ScriptLineNumber))"; exit 1 }
$root = Split-Path $PSScriptRoot
$tree = [Management.Automation.Language.Parser]::ParseFile("$root/install.ps1", [ref]$null, [ref]$null)
foreach ($name in 'Test-Ed25519', 'From-Hex') {
    $f = $tree.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name }.GetNewClosure(), $true)
    Invoke-Expression $f.Extent.Text
}
$count = 0
function Check($ok, $what) { $script:count++; if (-not $ok) { throw "WRONG: $what. It said: $script:said" }; Write-Host "ok  $what" }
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
$real = 'v0.8.31'
$dir = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString('N'))
$release = Join-Path $dir "download/$real"; $latest = Join-Path $dir 'latest/download'
New-Item -ItemType Directory $release, $latest | Out-Null
$ProgressPreference = 'SilentlyContinue'
foreach ($n in 'manifest.txt', 'manifest.sig', 'Winy.exe') { Invoke-WebRequest "https://github.com/n0z0/winy/releases/download/$real/$n" -OutFile "$release/$n" -UseBasicParsing }
$text = [IO.File]::ReadAllBytes("$release/manifest.txt"); $sig = [IO.File]::ReadAllText("$release/manifest.sig"); $exe = [IO.File]::ReadAllBytes("$release/Winy.exe")
$time = Measure-Command { $script:good = Test-Ed25519 $text (From-Hex $sig.Trim()) (From-Hex $pub) }
Check $good ("the release $real, {0:N1} s" -f $time.TotalSeconds)

# the whole script against a copy of that release on this machine, sound and spoiled. -Check: it starts nothing
if ($env:PROCESSOR_ARCHITECTURE -eq 'AMD64') {
    $port = Get-Random -Minimum 20000 -Maximum 40000
    $server = Start-Process python -ArgumentList '-m', 'http.server', $port, '--bind', '127.0.0.1', '--directory', $dir -PassThru -RedirectStandardError "$dir/server.log" -RedirectStandardOutput "$dir/server.out"
    try {
        $copy = "$dir/install.ps1"
        [IO.File]::WriteAllText($copy, [IO.File]::ReadAllText("$root/install.ps1").Replace("'https://github.com/n0z0/winy/releases'", "'http://127.0.0.1:$port'").Replace("'https://n0z0.if.co.id/winy/release'", "'http://127.0.0.1:$port/copy'"))
        for ($i = 0; $i -lt 40; $i++) { try { $null = Invoke-WebRequest "http://127.0.0.1:$port/" -UseBasicParsing; break } catch { Start-Sleep -Milliseconds 250 } }
        function Put([byte[]]$manifest, $signature, [byte[]]$program) {
            foreach ($d in $release, $latest) {
                [IO.File]::WriteAllBytes("$d/manifest.txt", $manifest)
                Remove-Item "$d/manifest.sig" -ErrorAction SilentlyContinue
                if ($null -ne $signature) { [IO.File]::WriteAllText("$d/manifest.sig", $signature) }
            }
            [IO.File]::WriteAllBytes("$release/Winy.exe", $program)
        }
        function Try-It { $script:said = & $copy -Check *>&1 | Out-String; $said }
        $ready = 'Nothing was changed|Tidak ada yang diubah'
        Put $text $sig $exe
        $said = Try-It; Check ($said -match $ready) "goes on: a sound release"
        Put $text $null $exe
        $said = Try-It; Check ($said -notmatch $ready -and $said -match 'manifest.sig') 'stops: the signature is missing'
        Put $text '' $exe
        $said = Try-It; Check ($said -notmatch $ready -and $said -match 'signature|Tanda tangan') 'stops: the signature is empty'
        $other = $sig.Trim(); $other = $(if ($other[0] -eq '0') { '1' } else { '0' }) + $other.Substring(1)
        Put $text $other $exe
        $said = Try-It; Check ($said -notmatch $ready -and $said -match 'signature|Tanda tangan') 'stops: the signature is wrong'
        # somebody swaps the program and writes its SHA-256 into the manifest: what the check of the hash alone let through
        $bad = [byte[]]$exe.Clone(); $bad[5000] = $bad[5000] -bxor 1
        $sha = [Security.Cryptography.SHA256]::Create(); $h = { param($b) -join ($sha.ComputeHash([byte[]]$b) | ForEach-Object { $_.ToString('x2') }) }
        $forged = [Text.Encoding]::ASCII.GetBytes([Text.Encoding]::ASCII.GetString($text).Replace((& $h $exe), (& $h $bad)))
        Put $forged $sig $bad
        $said = Try-It; Check ($said -notmatch $ready -and $said -match 'signature|Tanda tangan') 'stops: another program with a manifest to match'
        Put $text $sig $bad
        $said = Try-It; Check ($said -notmatch $ready -and $said -match 'SHA-256') 'stops: another program with the real manifest'
        # the server of the releases is not reached: the copy on the site, checked in the same way
        New-Item -ItemType Directory "$dir/copy" | Out-Null; Copy-Item "$release/manifest.txt", "$release/manifest.sig", "$release/Winy.exe" "$dir/copy"
        $text2 = [IO.File]::ReadAllText($copy).Replace("'http://127.0.0.1:$port'", "'http://127.0.0.1:1'"); [IO.File]::WriteAllText($copy, $text2)
        $said = Try-It; Check ($said -notmatch $ready -and $said -match 'SHA-256') 'stops: another program in the copy'
        [IO.File]::WriteAllBytes("$dir/copy/Winy.exe", $exe)
        $said = Try-It; Check ($said -match $ready) 'goes on: a sound copy, without the server of the releases'
    } finally { Stop-Process $server -Force -ErrorAction SilentlyContinue }
}
Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
Write-Host "::notice title=install.ps1 in PowerShell $($PSVersionTable.PSVersion)::OK, $count checks"
