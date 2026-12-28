@echo off
chcp 65001 >nul
title CleanUp 2.3.1
color 0B
cd /d "%~dp0"

powershell.exe -NoProfile -File "%~dp0CleanUp.ps1"

echo.
pause
