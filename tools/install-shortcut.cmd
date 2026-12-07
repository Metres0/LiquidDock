@echo off
setlocal
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install-shortcut.ps1" %*
pause
