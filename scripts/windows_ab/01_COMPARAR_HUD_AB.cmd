@echo off
setlocal
cd /d "%~dp0"
echo Autofact HUD A/B - Comparacion completa: 16 arranques; aproximadamente 15-20 minutos.
echo Sin administrador. Datos aislados. No se sube nada.
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Medir-AB.ps1"
set "RC=%ERRORLEVEL%"
if not "%RC%"=="0" echo Prueba incompleta. Conserva el ZIP parcial y el mensaje.
echo.
pause
exit /b %RC%
