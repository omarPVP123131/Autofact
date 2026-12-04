@echo off
setlocal
cd /d "%~dp0"
echo Autofact r7 - Prueba local en Windows. Duracion aproximada: 10-15 minutos.
echo Sin administrador, sin subidas automaticas, sin modificar partidas personales.
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Medir-PC.ps1"
set "RC=%ERRORLEVEL%"
if not "%RC%"=="0" echo No se completo la prueba. Conserva el ZIP parcial si se genero.
echo.
pause
exit /b %RC%
