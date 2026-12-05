@echo off
setlocal
title Souls Engine Launcher
set "LAUNCHER=%~dp0souls_launcher.ps1"
if not exist "%LAUNCHER%" set "LAUNCHER=%~dp0tools\souls_launcher.ps1"
where pwsh >nul 2>&1
if %errorlevel%==0 (
    pwsh -NoProfile -ExecutionPolicy Bypass -File "%LAUNCHER%"
) else (
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%LAUNCHER%"
)
