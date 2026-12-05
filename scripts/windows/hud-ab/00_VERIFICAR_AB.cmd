@echo off
setlocal
cd /d "%~dp0"
echo Autofact HUD A/B - Diagnostico corto opcional: dos perfiles, no bateria completa.
echo Sin administrador. Datos aislados. No se sube nada.
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Medir-AB.ps1" -Smoke
set "RC=%ERRORLEVEL%"
if not "%RC%"=="0" echo Prueba incompleta. Conserva el ZIP parcial y el mensaje.
echo.
pause
exit /b %RC%
