@echo off
setlocal EnableExtensions
chcp 65001 >nul
title EVGA Z10 Optimizado - Configurar en esta PC

set "SILENT=0"
if /i "%~1"=="/silent" set "SILENT=1"

for %%I in ("%~dp0.") do set "ROOT=%%~fI"
set "Z10_ROOT=%ROOT%"

if not exist "%ROOT%\app\EVGA.exe" (
    echo [ERROR] No se encontro "%ROOT%\app\EVGA.exe".
    if "%SILENT%"=="0" pause
    exit /b 1
)
if not exist "%ROOT%\lcd\runtime\pythonw.exe" (
    echo [ERROR] No se encontro el runtime portable "%ROOT%\lcd\runtime\pythonw.exe".
    if "%SILENT%"=="0" pause
    exit /b 1
)

echo ========================================================
echo   EVGA Z10 Optimizado - Configuracion Portable
echo ========================================================
echo Carpeta actual: "%ROOT%"
echo.

echo [1/4] Preparando carpetas de configuracion y desbloqueando archivos...
if not exist "%APPDATA%\EVGA" mkdir "%APPDATA%\EVGA"
if not exist "%APPDATA%\EVGA\GamingKeyboard" mkdir "%APPDATA%\EVGA\GamingKeyboard"
if exist "%APPDATA%\EVGA\GamingKeyboard\MacroSetting\" rmdir "%APPDATA%\EVGA\GamingKeyboard\MacroSetting" 2>nul
if exist "%APPDATA%\EVGA\GamingKeyboard\TimerSetting\" rmdir "%APPDATA%\EVGA\GamingKeyboard\TimerSetting" 2>nul

powershell -NoProfile -ExecutionPolicy Bypass -Command "$r=$env:Z10_ROOT; Get-ChildItem -LiteralPath $r -Recurse -File -ErrorAction SilentlyContinue | Unblock-File -ErrorAction SilentlyContinue" >nul 2>&1

echo [2/4] Actualizando acceso directo unificado para esta PC...
powershell -NoProfile -ExecutionPolicy Bypass -Command "$r=$env:Z10_ROOT; Remove-Item -LiteralPath (Join-Path $r 'EVGA Z10 Unleash.lnk'), (Join-Path $r 'Z10 LCD Optimizado.lnk') -ErrorAction SilentlyContinue; $sh=New-Object -ComObject WScript.Shell; $s=$sh.CreateShortcut((Join-Path $r 'EVGA Z10 Optimizado.lnk')); $s.TargetPath=(Join-Path $r 'lcd\runtime\pythonw.exe'); $s.Arguments=('\"' + (Join-Path $r 'lcd\z10_lcd.pyw') + '\" --open-ui'); $s.WorkingDirectory=(Join-Path $r 'lcd'); $s.IconLocation=(Join-Path $r 'app\icon.ico,0'); $s.Save()"
if errorlevel 1 (
    echo [AVISO] No se pudieron actualizar los accesos directos .lnk.
)

echo [3/4] Configurando inicio automatico con Windows...
reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v "Z10_LCD_Optimizado" /t REG_SZ /d "\"%ROOT%\lcd\runtime\pythonw.exe\" \"%ROOT%\lcd\z10_lcd.pyw\"" /f >nul
reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" /v "Z10_LCD_Optimizado" /t REG_BINARY /d 020000000000000000000000 /f >nul

set "ADD_HID=S"
if "%SILENT%"=="0" (
    echo.
    set /p ADD_HID="Activar tambien hid.exe de EVGA al inicio (necesario para teclas E1-E7 e iluminacion)? [S/N, Enter=S]: "
)
if /i "%ADD_HID%"=="N" (
    reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v "EVGA Unleash Keyboard Tuning Utility" /f >nul 2>&1
    echo     Solo Z10_LCD_Optimizado quedo en el inicio de Windows.
) else (
    reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v "EVGA Unleash Keyboard Tuning Utility" /t REG_SZ /d "\"%ROOT%\app\hid.exe\"" /f >nul
    reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" /v "EVGA Unleash Keyboard Tuning Utility" /t REG_BINARY /d 020000000000000000000000 /f >nul
    echo     Z10_LCD_Optimizado y EVGA hid.exe quedaron habilitados al inicio de Windows.
)

echo [4/4] Iniciando servicios ahora...
if /i not "%ADD_HID%"=="N" (
    tasklist /FI "IMAGENAME eq hid.exe" 2>nul | find /I "hid.exe" >nul
    if errorlevel 1 (
        pushd "%ROOT%\app"
        start "" "%ROOT%\app\hid.exe"
        popd
    )
)
if "%SILENT%"=="0" (
    call "%ROOT%\lcd\iniciar_lcd.bat"
    echo.
    echo Listo! Esta PC quedo configurada.
    echo Si abres EVGA.exe por primera vez, elige el idioma Espanol si aparece en ingles,
    echo y en GESTOR LCD deja seleccionado "Z10 LCD OPTIMIZADO" + APPLY.
    pause
)
exit /b 0
