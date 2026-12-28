# Fetch only the exact, checksum-pinned official PDFium Windows x64 artifact.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$dest = Join-Path $root 'vendor\pdfium\x86_64-pc-windows-gnu'
$downloads = Join-Path $root '.downloads'
$url = 'https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F7881/pdfium-win-x64.tgz'
$archiveHash = '73CC0DE638AC2095E7445BF56A38200A5B7C7CA0E9F4BA144598F2457377AC08'
$dllHash = '79D4676B656CFB1ABCEA88F9ADE3B4B0826C5200382DB5F4EC72A636C598C118'
$dll = Join-Path $dest 'pdfium.dll'
if (Test-Path -LiteralPath $dll -PathType Leaf) {
    if ((Get-FileHash -LiteralPath $dll -Algorithm SHA256).Hash -ne $dllHash) { throw 'Existing PDFium DLL has different bytes. Move it aside manually before retrying.' }
    Write-Host 'Pinned PDFium DLL is already present and verified.'
    return
}
New-Item -ItemType Directory -Force -Path $dest,$downloads | Out-Null
$archive = Join-Path $downloads 'pdfium-win-x64-7881.tgz'
if (!(Test-Path -LiteralPath $archive -PathType Leaf)) { Invoke-WebRequest -Uri $url -OutFile $archive }
if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $archiveHash) { throw 'Downloaded PDFium archive hash mismatch. Do not use it.' }
# Only the explicitly named DLL is unpacked from the verified archive.
& tar.exe -xzf $archive -C $downloads bin/pdfium.dll
if ($LASTEXITCODE -ne 0) { throw 'PDFium archive extraction failed.' }
$source = Join-Path $downloads 'bin\pdfium.dll'
if ((Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash -ne $dllHash) { throw 'Extracted DLL hash mismatch.' }
Copy-Item -LiteralPath $source -Destination $dll
Write-Host 'Official PDFium 151.0.7881.0 Windows x64 verified.'
