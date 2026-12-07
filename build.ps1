#Requires -Version 5.1
$ErrorActionPreference = 'Stop'

Push-Location $PSScriptRoot
try {
    $cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
    if (-not $cargo) {
        $cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
    }
    if (-not (Test-Path $cargo)) {
        throw 'cargo not found. Install Rust from https://rustup.rs first.'
    }

    Write-Host '==> cargo build --release' -ForegroundColor Cyan
    & $cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }

    $dist = Join-Path $PSScriptRoot 'dist\LiquidDock'
    New-Item -ItemType Directory -Force -Path $dist | Out-Null
    Copy-Item (Join-Path $PSScriptRoot 'target\release\LiquidDock.exe') $dist -Force
    Copy-Item (Join-Path $PSScriptRoot 'README.md') $dist -Force
    Copy-Item (Join-Path $PSScriptRoot 'LICENSE') $dist -Force

    $exe = Join-Path $dist 'LiquidDock.exe'
    $size = [math]::Round((Get-Item $exe).Length / 1KB, 0)
    Write-Host ''
    Write-Host "Done: $exe ($size KB)" -ForegroundColor Green
    Write-Host 'Tip: run .\tools\install-shortcut.ps1 to create a desktop shortcut.' -ForegroundColor DarkGray
}
finally {
    Pop-Location
}
