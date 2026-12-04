@echo off
setlocal
cd /d "%~dp0"
echo Autofact r7 - piloto v3. Comprobacion corta de teclas, pausa y luz.
echo Duracion aproximada: 1-2 minutos. No es la bateria completa.
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Medir-PC.ps1" -Smoke
set "RC=%ERRORLEVEL%"
if not "%RC%"=="0" echo Conserva el ZIP parcial si se genero.
pause
exit /b %RC%
