# Installs Winy, or updates it when it is already installed. In PowerShell:
#
#   irm https://n0z0.if.co.id/winy/install.ps1 | iex
#
# With options:
#
#   & ([scriptblock]::Create((irm https://n0z0.if.co.id/winy/install.ps1))) -Check
#   & ([scriptblock]::Create((irm https://n0z0.if.co.id/winy/install.ps1))) -Components topbar,rust-search
#
#   -Check        look at the PC and the release, download and verify, but start nothing
#   -Restart      after an update, restart the Winy programs that are open without asking (unsaved text in them is lost)
#   -KeepTelemetry  leave the telemetry of Windows as it is
#   -Components   install these without the window ("all" = the default ones; names: README, "What gets installed")
#
# Privacy: the script also installs Winy's `debloat` component, which reduces the telemetry of Windows, Edge and Office (Windows
# Home and Pro always send a minimum) and turns off error reports, the advertising ID, Copilot, Recall, activity history and the cloud clipboard. Old values are saved first;
# `Winy.exe uninstall debloat` puts them back. Windows Update, Defender and SmartScreen stay on and still contact Microsoft.
#
# Nothing in Windows is loosened: the execution policy, SmartScreen, UAC and the antivirus stay as they are. Run this way
# the script needs no change of the execution policy. Windows asks for administrator rights when Winy itself starts.
# The release's manifest.txt must carry the project's ed25519 signature, and Winy.exe the SHA-256 written there. An update is
# done by the installed Winy.exe, which checks both again. Programs may stay open: a running exe is renamed to .old and the new one takes
# its name, so an open window goes on with the old version until it is started again.
# Written for Windows PowerShell 5.1 and PowerShell 7. ASCII only.
param([switch]$Check, [switch]$Restart, [switch]$KeepTelemetry, [string[]]$Components = @())

function Install-Winy {
    param([switch]$Check, [switch]$Restart, [switch]$KeepTelemetry, [string[]]$Components)
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue' # the progress bar makes downloads in 5.1 many times slower
    $releases = 'https://github.com/n0z0/winy/releases'
    $copy = 'https://n0z0.if.co.id/winy/release' # the newest release once more, for a PC that does not reach the first; checked in the same way
    $publicKey = '24ee2e3a70b20559d5a93332a82c6ca09c1b9eefdda1b7fa1b62acc6bee326e0' # update-key.pub, also built into Winy.exe
    $indonesian = (Get-UICulture).TwoLetterISOLanguageName -eq 'id'
    function T($id, $en) { if ($indonesian) { $id } else { $en } }
    function Say($text) { Write-Host "[Winy] $text" }
    function Ver($text) { if ("$text".Trim() -match '^v?(\d+\.\d+\.\d+)$') { [version]$Matches[1] } }
    function Text($file) { if (Test-Path -LiteralPath $file) { [IO.File]::ReadAllText($file).Trim() } }
    function Get-File($url, $out) {
        for ($try = 1; ; $try++) {
            try { Invoke-WebRequest -Uri $url -OutFile $out -UseBasicParsing; return }
            catch {
                $why = $_.Exception.Message
                if ($try -ge 3) {
                    if ("$url".StartsWith($releases)) { try { Invoke-WebRequest -Uri "$copy/$("$url".Split('/')[-1])" -OutFile $out -UseBasicParsing; return } catch { Remove-Item -LiteralPath $out -Force -ErrorAction SilentlyContinue } }
                    throw (T "Gagal mengunduh $url : $why" "Could not download $url : $why")
                }
                Start-Sleep -Seconds 2
            }
        }
    }
    # RFC 8032, with plain numbers: Windows PowerShell has no ed25519 of its own. Nothing here is secret, so it need not be constant in time.
    # true when `signature` (64 bytes) over `message` was made with the private half of `key` (32 bytes)
    function Test-Ed25519([byte[]]$message, [byte[]]$signature, [byte[]]$key) {
        Add-Type -AssemblyName System.Numerics
        if ($signature.Length -ne 64 -or $key.Length -ne 32) { return $false }
        $number = { param([byte[]]$b) [Numerics.BigInteger]::new([byte[]]($b + [byte]0)) } # little endian, never negative
        $one = [Numerics.BigInteger]::One
        $p = [Numerics.BigInteger]::Pow(2, 255) - 19
        $order = [Numerics.BigInteger]::Pow(2, 252) + [Numerics.BigInteger]::Parse('27742317777372353535851937790883648493')
        $mod = { param($n) $r = [Numerics.BigInteger]::Remainder($n, $p); if ($r.Sign -lt 0) { $r + $p } else { $r } }
        $power = { param($n, $e) [Numerics.BigInteger]::ModPow($n, $e, $p) }
        $d = & $mod ((& $power ([Numerics.BigInteger]121666) ($p - 2)) * -121665)
        # a point is X, Y, Z, T with x = X/Z, y = Y/Z, x*y = T/Z
        $add = {
            param($a, $b)
            $m = & $mod (($a[1] - $a[0]) * ($b[1] - $b[0])); $n = & $mod (($a[1] + $a[0]) * ($b[1] + $b[0]))
            $c = & $mod ($a[3] * $b[3] * $d * 2); $z = & $mod ($a[2] * $b[2] * 2)
            $e = $n - $m; $f = $z - $c; $g = $z + $c; $h = $n + $m
            , @((& $mod ($e * $f)), (& $mod ($g * $h)), (& $mod ($f * $g)), (& $mod ($e * $h)))
        }
        $times = {
            param($point, $n)
            $sum = @([Numerics.BigInteger]::Zero, $one, $one, [Numerics.BigInteger]::Zero)
            while ($n.Sign -gt 0) {
                if (-not $n.IsEven) { $sum = & $add $sum $point }
                $point = & $add $point $point
                $n = [Numerics.BigInteger]::Divide($n, 2)
            }
            , $sum
        }
        $unpack = {
            param([byte[]]$b)
            $b = [byte[]]$b.Clone(); $odd = $b[31] -ge 128; $b[31] = $b[31] -band 127
            $y = & $number $b
            if ($y -ge $p) { return $null }
            $square = & $mod (($y * $y - 1) * (& $power (& $mod ($d * $y * $y + 1)) ($p - 2)))
            $x = & $power $square ([Numerics.BigInteger]::Divide($p + 3, 8))
            if ((& $mod ($x * $x)) -ne $square) { $x = & $mod ($x * (& $power ([Numerics.BigInteger]2) ([Numerics.BigInteger]::Divide($p - 1, 4)))) }
            if ((& $mod ($x * $x)) -ne $square -or ($x.IsZero -and $odd)) { return $null }
            if ($x.IsEven -eq $odd) { $x = $p - $x }
            , @($x, $y, $one, (& $mod ($x * $y)))
        }
        $s = & $number $signature[32..63]
        if ($s -ge $order) { return $false }
        $r = & $unpack $signature[0..31]
        $a = & $unpack $key
        if (-not $r -or -not $a) { return $false }
        $sha = [Security.Cryptography.SHA512]::Create()
        try { $k = [Numerics.BigInteger]::Remainder((& $number $sha.ComputeHash([byte[]]($signature[0..31] + $key + $message))), $order) } finally { $sha.Dispose() }
        $g = & $unpack ([byte[]](@(0x58) + @(0x66) * 31)) # the base point, y = 4/5
        $left = & $times $g $s
        $right = & $add $r (& $times $a $k)
        (& $mod ($left[0] * $right[2])) -eq (& $mod ($right[0] * $left[2])) -and (& $mod ($left[1] * $right[2])) -eq (& $mod ($right[1] * $left[2]))
    }
    function From-Hex($text) { if ("$text" -notmatch '^([0-9a-fA-F]{2})+$') { return , [byte[]]@() }; , [byte[]]@(for ($i = 0; $i -lt $text.Length; $i += 2) { [Convert]::ToByte($text.Substring($i, 2), 16) }) }

    # starts Winy.exe with administrator rights (its manifest asks for them) and returns the exit code
    function Start-Winy($exe, [string[]]$arguments, [switch]$Admin) {
        $start = @{ FilePath = $exe; PassThru = $true }
        if ($Admin) { $start.Verb = 'RunAs' } # an exe whose manifest does not ask by itself
        if ($arguments) { $start.ArgumentList = $arguments; $start.Wait = $true; $start.WindowStyle = 'Hidden' }
        try { $process = Start-Process @start }
        catch { throw (T "Winy tidak dijalankan: $($_.Exception.Message)" "Winy was not started: $($_.Exception.Message)") }
        if ($arguments) { $process.ExitCode }
    }

    # that release's Winy.exe, with the hash its signed manifest names
    function Get-Winy($latest, $hash, $to) {
        Say (T "Mengunduh Winy $latest..." "Downloading Winy $latest...")
        $exe = Join-Path $to 'Winy.exe'
        Get-File "$releases/download/$latest/Winy.exe" $exe # this version, also if a newer one appears meanwhile
        if (-not (Test-Path -LiteralPath $exe)) { throw (T 'Winy.exe hilang setelah diunduh, mungkin dikarantina antivirus.' 'Winy.exe disappeared after the download, the antivirus may have quarantined it.') }
        if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -ne $hash) { throw (T 'SHA-256 Winy.exe tidak cocok dengan manifest. File dihapus.' 'The SHA-256 of Winy.exe does not match the manifest. The file was deleted.') }
        Say (T 'SHA-256 cocok.' 'SHA-256 matches.')
        $exe
    }

    # the open programs still run the version they were started with: only those are ended and started again
    function Restart-Programs($exe) {
        if (-not $Restart) {
            Say (T 'Program Winy yang sedang terbuka masih memakai versi lama sampai dijalankan ulang.' 'Winy programs that are open keep the old version until they are started again.')
            Say (T 'Restart menutup jendelanya: simpan dulu teks di Notepad dan tunggu penyalinan file selesai.' 'A restart closes their windows: save your text in Notepad and let file copies finish first.')
            $answer = try { Read-Host (T '[Winy] Restart sekarang? [y/N]' '[Winy] Restart them now? [y/N]') } catch { '' }
            if ("$answer".Trim() -notmatch '^(y|ya|yes)$') {
                Say (T 'Tidak direstart. Versi baru dipakai setelah Anda masuk lagi ke Windows.' 'Not restarted. The new version is used after you sign in to Windows again.')
                return
            }
        }
        $code = Start-Winy $exe @('autoupdate', 'restart', 'all')
        if ($code -eq 0) { Say (T 'Program Winy sudah memakai versi baru.' 'The Winy programs now run the new version.') }
        else { Say (T 'Sebagian program belum bisa direstart. Keluar lalu masuk lagi ke Windows.' 'Some programs could not be restarted. Sign out of Windows and in again.') }
    }

    # -All: also the settings that came after v0.8.12
    function Test-Privacy([switch]$All) {
        $policy = Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection' -ErrorAction SilentlyContinue
        $service = Get-ItemProperty -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Services\DiagTrack' -ErrorAction SilentlyContinue
        $policy -and $policy.AllowTelemetry -eq 0 -and (-not $All -or $policy.LimitDumpCollection -eq 1) -and (-not $service -or $service.Start -eq 4)
    }

    # a failure here is reported and does not stop the installation
    function Protect-Privacy($exe) {
        if ($KeepTelemetry) { return }
        if (Test-Privacy -All) { Say (T 'Telemetri Windows sudah dikurangi.' 'Windows telemetry is already reduced.'); return }
        Say (T 'Mengurangi telemetri Windows, Edge, dan Office, dan mematikan laporan error, ID iklan, Copilot, dan Recall. Pilih Yes saat Windows meminta izin.' 'Reducing the telemetry of Windows, Edge and Office, and turning off error reports, the advertising ID, Copilot and Recall. Choose Yes when Windows asks.')
        $debloat = Join-Path $programs 'debloat\debloat.exe'
        try {
            # already installed: `install` would skip it, --apply adds what is missing and notes the old values as well
            $code = if (Test-Path -LiteralPath $debloat) { Start-Winy $debloat @('--apply') -Admin } else { Start-Winy $exe @('install', 'debloat', '--yes') }
        } catch { $code = $_.Exception.Message }
        if (Test-Privacy) {
            Say (T 'Telemetri dikurangi. Berlaku penuh setelah restart PC. Windows Home dan Pro tetap mengirim data minimum. Windows Update dan Defender tetap menyala.' 'Telemetry is reduced, fully after a restart of the PC. Windows Home and Pro still send a minimum. Windows Update and Defender stay on.')
            Say (T "Untuk mengembalikan, di terminal administrator: & '$installed' uninstall debloat" "To put it back, in an administrator terminal: & '$installed' uninstall debloat")
        } else {
            Say (T "Telemetri BELUM dikurangi ($code). Catatannya di $env:ProgramData\plugin-launcher\install.log" "Telemetry is NOT reduced ($code). The log is $env:ProgramData\plugin-launcher\install.log")
        }
    }

    # ---------- the PC ----------
    if ([Environment]::OSVersion.Platform -ne 'Win32NT' -or [Environment]::OSVersion.Version.Major -lt 10) {
        throw (T 'Winy butuh Windows 10 atau 11.' 'Winy needs Windows 10 or 11.')
    }
    # a 32-bit PowerShell sees x86 in the first variable and the real processor in the second
    $cpu = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
    if ($cpu -ne 'AMD64') { throw (T "Winy hanya dirilis untuk x64, PC ini $cpu." "Winy is released for x64 only, this PC is $cpu.") }
    foreach ($name in $Components) {
        if ($name -notmatch '^[a-z0-9-]+$') { throw (T "Nama komponen tidak dikenal: $name" "Not a component name: $name") }
    }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    # the project's older releases, under another name, change the same parts of Windows: both at once would break each other
    $keys = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*'
    $older = @(Get-ItemProperty -Path $keys -ErrorAction SilentlyContinue |
        Where-Object { $_.PSChildName -ne 'Winy' -and "$($_.UninstallString)" -like '*.exe" rollback --yes' })
    if ($older) {
        $what = $older[0].DisplayName
        throw (T "Versi lama ($what) masih terpasang. Hapus dulu lewat Pengaturan > Aplikasi > Aplikasi terinstal, lalu ulangi." "The older version ($what) is still installed. Remove it in Settings > Apps > Installed apps, then try again.")
    }

    # ---------- the release ----------
    $work = Join-Path ([IO.Path]::GetTempPath()) ('Winy-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $work | Out-Null
    $keep = $false
    try {
        Say (T 'Memeriksa rilis terbaru...' 'Checking the latest release...')
        $manifest = Join-Path $work 'manifest.txt'
        Get-File "$releases/latest/download/manifest.txt" $manifest
        $lines = @([IO.File]::ReadAllLines($manifest))
        if ($lines[0].Trim() -ne 'winy-manifest 1') { throw (T 'Rilis terbaru bukan rilis Winy.' 'The latest release is not a Winy release.') }
        $latest = $null; $hash = $null
        foreach ($line in $lines) {
            if ($line -match '^version (v\d+\.\d+\.\d+)\s*$') { $latest = $Matches[1] }
            if ($line -match '^([0-9a-fA-F]{64})\s+Winy\.exe\s*$') { $hash = $Matches[1] }
        }
        if (-not $latest -or -not $hash) { throw (T 'Manifest rilis tidak lengkap.' 'The release manifest is incomplete.') }
        # the signature of that very version, also if a newer one appears meanwhile. Whoever swaps files in a release cannot make one
        $signature = Join-Path $work 'manifest.sig'
        Get-File "$releases/download/$latest/manifest.sig" $signature
        if (-not (Test-Ed25519 ([IO.File]::ReadAllBytes($manifest)) (From-Hex (Text $signature)) (From-Hex $publicKey))) {
            throw (T 'Tanda tangan rilis tidak sah. Tidak ada yang dipasang.' 'The signature of the release is not valid. Nothing was installed.')
        }
        Say (T 'Tanda tangan rilis sah.' 'The signature of the release is valid.')

        # ---------- already installed: update ----------
        $programs = if ($env:ProgramW6432) { $env:ProgramW6432 } else { $env:ProgramFiles }
        $folder = Join-Path $programs 'Winy'
        $installed = Join-Path $folder 'Winy.exe'
        if (Test-Path -LiteralPath $installed) {
            # plugins.txt stays behind version.txt when an update was cut off half way
            $have = { @((Ver (Text (Join-Path $folder 'version.txt'))), (Ver (Text (Join-Path $folder 'plugins.txt')))) | Where-Object { $_ } | Sort-Object | Select-Object -First 1 }
            $now = & $have
            $shown = if ($now) { "v$now" } else { '?' }
            if ($now -and $now -ge (Ver $latest)) {
                Say (T "Winy sudah versi terbaru ($shown)." "Winy is up to date ($shown).")
                if ($Restart -and -not $Check) { Restart-Programs $installed }
            }
            elseif ($Check) { Say (T "Update tersedia: $shown -> $latest. Tidak ada yang diubah." "Update available: $shown -> $latest. Nothing was changed.") }
            else {
                Say (T "Update $shown -> $latest. Pilih Yes saat Windows meminta izin administrator." "Updating $shown -> $latest. Choose Yes when Windows asks for administrator rights.")
                $code = Start-Winy $installed @('autoupdate', 'approved', $latest)
                $now = & $have
                if ($code -ne 0 -or -not $now -or $now -lt (Ver $latest)) {
                    # the installed one could not get it: what this script downloads takes its place
                    Say (T 'Winy yang terpasang tidak bisa mengunduhnya sendiri. Mengunduh langsung dari sini. Pilih Yes sekali lagi.' 'The installed Winy could not download it by itself. Downloading it here instead. Choose Yes once more.')
                    $code = Start-Winy (Get-Winy $latest $hash $work) @('autoupdate', 'take')
                    $now = & $have
                }
                if ($code -ne 0 -or -not $now -or $now -lt (Ver $latest)) {
                    throw (T "Update belum selesai (kode $code). Coba lagi sebentar lagi; catatannya di $env:ProgramData\plugin-launcher\install.log" "The update did not finish (code $code). Try again in a moment; the log is $env:ProgramData\plugin-launcher\install.log")
                }
                Say (T "Selesai: Winy $latest terpasang." "Done: Winy $latest is installed.")
                Restart-Programs $installed
            }
            if (-not $Check) { Protect-Privacy $installed }
            if (-not $Components) {
                if ($Check -or $Restart) {
                    Say (T "Untuk menambah atau menghapus komponen, buka: $installed" "To add or remove components, open: $installed")
                    return
                }
                Say (T 'Membuka Winy. Untuk memasang yang belum ada, atau mengulang yang gagal: pilih Yes, klik komponennya, lalu tekan tombol di kanan bawah.' 'Opening Winy. To install what is missing, or to repeat what failed: choose Yes, click the component, then press the button at the lower right.')
                try { Start-Winy $installed } catch { Say (T 'Jendelanya tidak dibuka. Winy ada di menu Start.' 'The window was not opened. Winy is in the Start menu.') }
                return
            }
            if ($Check) { return }
            $exe = $installed
        } else {
            # ---------- first install ----------
            $exe = Get-Winy $latest $hash $work
            if ($Check) { Say (T 'Siap dipasang. Tidak ada yang diubah.' 'Ready to install. Nothing was changed.'); return }
        }

        # ---------- start ----------
        if ($exe -ne $installed) { Protect-Privacy $exe }
        if ($Components) {
            Say (T "Memasang: $($Components -join ', '). Pilih Yes saat Windows meminta izin administrator." "Installing: $($Components -join ', '). Choose Yes when Windows asks for administrator rights.")
            $code = Start-Winy $exe (@('install') + $Components + '--yes')
            if ($code -ne 0) { throw (T "Ada komponen yang gagal (kode $code). Catatannya di $env:ProgramData\plugin-launcher\install.log" "A component failed (code $code). The log is $env:ProgramData\plugin-launcher\install.log") }
            Say (T 'Selesai.' 'Done.')
        } else {
            Say (T 'Panduan memilih komponen (jangan pilih semuanya sekaligus):' 'Which components to pick (not all of them at once):')
            Say (T '  Mulai dengan    : Analisis disk, Penampil foto, Pengaturan, Winy Drop. Semuanya sudah terpilih.' '  Start with       : Disk analysis, Photo viewer, Settings, Winy Drop. They are already picked.')
            if (-not $KeepTelemetry) { Say (T '  Biarkan aktif   : Matikan yang tidak perlu. Ini yang mengurangi telemetri.' '  Leave on         : Turn off the junk. It is what keeps telemetry reduced.') }
            Say (T '  Nanti, bila mau : Taskbar, Manajer Tugas, Pencarian berkas. Mengganti bagian Windows, bisa dikembalikan.' '  Later, if wanted : Taskbar, Task Manager, File search. They replace parts of Windows and can be undone.')
            Say (T '  Pengguna mahir  : Pengganti Explorer; Notepad, Kalkulator, dkk.' '  Advanced         : Explorer replacement; Notepad, Calculator & co.')
            Say (T '  Hindari         : Hapus aplikasi. Menghapus aplikasi bawaan secara PERMANEN.' '  Avoid            : Remove apps. It removes the bundled apps FOR GOOD.')
            Say (T 'Membuka Winy. Pilih Yes saat Windows meminta izin administrator, lalu pilih komponen dan tekan Pasang.' 'Opening Winy. Choose Yes when Windows asks for administrator rights, then pick components and press Install.')
            Start-Winy $exe
            $keep = $true # the window runs from there
        }
    } finally {
        if (-not $keep) { Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue }
    }
}

# no `exit`: through `iex` it would close the person's window
try { Install-Winy -Check:$Check -Restart:$Restart -KeepTelemetry:$KeepTelemetry -Components $Components }
catch { Write-Host "[Winy] $($_.Exception.Message)" -ForegroundColor Red }
