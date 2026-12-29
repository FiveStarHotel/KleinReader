# Build portable Windows x64 package in this repository, without modifying OS settings.
param([ValidateRange(1,8)][int]$Jobs=2)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$target = 'x86_64-pc-windows-gnu'
$toolchain = '1.97.1-x86_64-pc-windows-gnu'
$dll = Join-Path $root "vendor\pdfium\$target\pdfium.dll"
if (!(Test-Path -LiteralPath $dll -PathType Leaf)) { throw 'Run scripts/fetch-pdfium.ps1 first.' }
if ((Get-FileHash -LiteralPath $dll -Algorithm SHA256).Hash -ne '79D4676B656CFB1ABCEA88F9ADE3B4B0826C5200382DB5F4EC72A636C598C118') { throw 'Pinned PDFium DLL hash mismatch.' }
$dest = Join-Path $root 'dist\KleinReader'
if (Test-Path -LiteralPath $dest) { throw 'dist/KleinReader already exists. Move it aside manually to avoid overwriting it.' }
$sysroot = (& rustup run $toolchain rustc --print sysroot).Trim()
if ($LASTEXITCODE -ne 0 -or !$sysroot) { throw 'Install the pinned Rust GNU toolchain with rustup first.' }
$bin = Join-Path $sysroot "lib\rustlib\$target\bin"
$self = Join-Path $bin 'self-contained'
$linker = Join-Path $self 'x86_64-w64-mingw32-gcc.exe'
if (!(Test-Path -LiteralPath $linker)) {
    $g = Get-Command x86_64-w64-mingw32-gcc.exe -ErrorAction SilentlyContinue
    if (!$g) { throw 'A compatible x86_64-w64-mingw32-gcc linker is required. Install a trusted MinGW-w64 toolchain and retry.' }
    $linker = $g.Source
}
$env:CC = $linker
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = $linker
$env:Path = "$self;$bin;$env:Path"
# GNU's linker needs a COFF icon resource, created by MinGW-w64 windres.
$windres = Get-Command x86_64-w64-mingw32-windres.exe -ErrorAction SilentlyContinue
if (!$windres) {
    $windres = Get-Command windres.exe -ErrorAction SilentlyContinue
}
if (!$windres) { throw 'MinGW-w64 windres is required to embed the Windows icon.' }
$env:WINDRES = $windres.Source
$env:CARGO_TARGET_DIR = Join-Path $root 'target'
$env:CARGO_PROFILE_RELEASE_LTO = 'off'
$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '8'
$env:CARGO_BUILD_JOBS = "$Jobs"
$env:TEMP = Join-Path $root 'build-tmp'
$env:TMP = $env:TEMP
New-Item -ItemType Directory -Force -Path $env:TEMP | Out-Null
# Remap machine-specific compilation paths to stable, public aliases.
$cargoHome=if($env:CARGO_HOME){$env:CARGO_HOME}else{Join-Path $env:USERPROFILE '.cargo'}
$rustupHome=if($env:RUSTUP_HOME){$env:RUSTUP_HOME}else{Join-Path $env:USERPROFILE '.rustup'}
$maps = @()
foreach ($pair in @(@($root,'/klein-reader'),@($cargoHome,'/cargo'),@($rustupHome,'/rustup'),@($env:USERPROFILE,'/user'))) {
    if ($pair[0]) {
        $maps += "--remap-path-prefix=$($pair[0])=$($pair[1])"
        $maps += "--remap-path-prefix=$($pair[0].Replace('\','/'))=$($pair[1])"
    }
}
$env:CARGO_ENCODED_RUSTFLAGS = $maps -join [char]31
Push-Location -LiteralPath $root
try {
    & rustup run $toolchain cargo build --release --locked --target $target
    if ($LASTEXITCODE -ne 0) { throw 'Rust build failed.' }
    New-Item -ItemType Directory -Path $dest | Out-Null
    Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR "$target\release\folio.exe") -Destination (Join-Path $dest 'KleinReader.exe')
    Copy-Item -LiteralPath $dll -Destination $dest
    Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination $dest
    Copy-Item -LiteralPath (Join-Path $root 'LICENSES.md') -Destination $dest
    Copy-Item -LiteralPath (Join-Path $root 'licenses') -Destination $dest -Recurse
    Get-FileHash -LiteralPath (Join-Path $dest 'KleinReader.exe'),(Join-Path $dest 'pdfium.dll') -Algorithm SHA256
} finally { Pop-Location }
