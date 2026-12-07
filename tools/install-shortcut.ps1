#Requires -Version 5.1
# Creates a desktop shortcut to LiquidDock.exe (with the app icon).
param(
    [string]$Exe = ''
)

$ErrorActionPreference = 'Stop'

if (-not $Exe) {
    $candidates = @(
        (Join-Path $PSScriptRoot '..\dist\LiquidDock\LiquidDock.exe'),
        (Join-Path $PSScriptRoot '..\target\release\LiquidDock.exe')
    )
    $Exe = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $Exe) {
        throw 'LiquidDock.exe not found. Run .\build.cmd first.'
    }
}

$exePath = (Resolve-Path $Exe).Path
$ws = New-Object -ComObject WScript.Shell
$desktop = [Environment]::GetFolderPath('Desktop')
$lnkPath = Join-Path $desktop 'LiquidDock.lnk'
$lnk = $ws.CreateShortcut($lnkPath)
$lnk.TargetPath = $exePath
$lnk.WorkingDirectory = Split-Path $exePath
$lnk.IconLocation = "$exePath,0"
$lnk.Description = 'LiquidDock - Windows 液态玻璃 Dock'
$lnk.Save()

Write-Host "Desktop shortcut created: $lnkPath" -ForegroundColor Green
