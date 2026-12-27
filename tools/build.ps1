# Menjalankan cargo dengan shim dlltool di PATH. Contoh: tools/build.ps1 build --release
$ErrorActionPreference = 'Stop'
$bin = Join-Path $PSScriptRoot 'dlltool-shim\bin'
$exe = Join-Path $bin 'dlltool.exe'
$src = Join-Path $PSScriptRoot 'dlltool-shim\dlltool.rs'
if ((rustc -vV) -match 'host: .*-windows-gnu$') {
    if (-not (Test-Path $exe) -or (Get-Item $src).LastWriteTime -gt (Get-Item $exe).LastWriteTime) {
        New-Item -ItemType Directory -Force $bin | Out-Null
        rustc -O $src -o $exe
        if ($LASTEXITCODE) { exit $LASTEXITCODE }
    }
    $env:PATH = "$bin;$env:PATH"
}
cargo @args
exit $LASTEXITCODE
