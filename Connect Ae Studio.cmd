@echo off
powershell.exe -NoProfile -STA -File "%~dp0Connect-AeStudio.ps1"
if errorlevel 1 pause
