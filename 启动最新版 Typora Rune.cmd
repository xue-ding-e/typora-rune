@echo off
setlocal
rem Choose the highest versioned package under dist\; never launch the legacy generic folder.
powershell.exe -WindowStyle Hidden -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\launch-latest.ps1"
if errorlevel 1 pause
