@echo off
chcp 65001 >nul
title EVGA Z10 - Instalar Espanol en Archivos de Programa

net session >nul 2>&1
if %errorlevel% neq 0 (
    echo [!] Haz clic derecho en este archivo y elige:
    echo     "Ejecutar como administrador"
    echo     (necesario para copiar la traduccion dentro de Archivos de programa x86^).
    pause
    exit /b 1
)

for %%I in ("%~dp0..") do set "ROOT=%%~fI"
set "EVGA=C:\Program Files (x86)\EVGA\EVGA Unleash Keyboard Tuning Utility"

echo [1/2] Actualizando traduccion al espanol en "%EVGA%\Lan"...
if not exist "%EVGA%\Lan\Skin_English.ini.bak" (
    copy /y "%EVGA%\Lan\Skin_English.ini" "%EVGA%\Lan\Skin_English.ini.bak" >nul
)
copy /y "%ROOT%\app\Lan\Skin_Spanish.ini" "%EVGA%\Lan\Skin_English.ini" >nul

echo.
set /p STOP_EVGA="Quieres quitar hid.exe (EVGA) del inicio de Windows para mantener el teclado mas rapido? [S/N]: "
if /i "%STOP_EVGA%"=="S" (
    reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v "EVGA Unleash Keyboard Tuning Utility" /f >nul 2>&1
    taskkill /im hid.exe /f >nul 2>&1
    echo     Autoinicio de EVGA hid.exe desactivado.
) else (
    echo     Se mantuvo EVGA hid.exe en el inicio (recuerda dejar Z10 LCD OPTIMIZADO marcado en Gestor LCD^).
)

echo.
echo [2/2] Listo!
pause
