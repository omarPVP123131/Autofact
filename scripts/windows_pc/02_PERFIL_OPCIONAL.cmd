@echo off
setlocal
cd /d "%~dp0"
echo Autofact r7 - Perfil opcional: NO usar sus FPS como benchmark.
echo Sin administrador, sin subidas automaticas, sin modificar partidas personales.
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Medir-PC.ps1" -Profile
set "RC=%ERRORLEVEL%"
if not "%RC%"=="0" echo No se completo la prueba. Conserva el ZIP parcial si se genero.
echo.
pause
exit /b %RC%
