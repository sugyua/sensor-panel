@echo off
chcp 65001 >nul
title Atualizar Painel de Sensores
cd /d "%~dp0"

echo ===============================================
echo  Atualizar Painel de Sensores - versao nova
echo ===============================================
echo.
echo Pasta nova: %~dp0
echo.

echo [1/3] Fechando o painel antigo...
taskkill /F /IM SensorPanel.exe >nul 2>&1
powershell -NoProfile -ExecutionPolicy Bypass -Command "Get-CimInstance Win32_Process -Filter \"Name='powershell.exe'\" | Where-Object { $_.ProcessId -ne $PID -and $_.CommandLine -match 'Painel\.ps1|SensorPanel\.ps1' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue; Write-Host ('  - Processo fechado: ' + $_.ProcessId) }"
timeout /t 2 /nobreak >nul
echo.

echo [2/3] Conferindo os arquivos novos...
if not exist "%~dp0Painel.ps1" goto :falta
if not exist "%~dp0Sensors.psm1" goto :falta
if not exist "%~dp0Sensors.cs" goto :falta
if not exist "%~dp0config.json" goto :falta
if not exist "%~dp0AbrirPainel.vbs" goto :falta
echo  Arquivos OK: Painel.ps1, Sensors.psm1, Sensors.cs, config.json, AbrirPainel.vbs
echo.

echo [3/3] Abrindo o painel novo...
wscript "%~dp0AbrirPainel.vbs"
timeout /t 3 /nobreak >nul
echo.
echo Pronto! O painel novo deve estar aberto no monitor secundario.
echo Se nao abrir, veja o arquivo Painel.log nesta mesma pasta.
echo.
pause
exit /b 0

:falta
echo.
echo ERRO: Falta um arquivo novo nesta pasta.
echo Extraia o ZIP inteiro numa pasta e rode o Atualizar.bat de dentro dela.
echo.
pause
exit /b 1
