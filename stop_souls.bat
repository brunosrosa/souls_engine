@echo off
title Parar Souls Engine
echo Encerrando daemons souls_server / souls_engine...
taskkill /F /T /IM souls_server.exe >nul 2>&1
taskkill /F /T /IM souls_engine.exe >nul 2>&1
echo Daemons souls_server / souls_engine finalizados.
exit /b 0
