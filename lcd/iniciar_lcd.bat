@echo off
setlocal
set "LCD_DIR=%~dp0"

if exist "%LCD_DIR%runtime\pythonw.exe" (
    start "" "%LCD_DIR%runtime\pythonw.exe" "%LCD_DIR%z10_lcd.pyw"
    exit /b 0
)

where pyw >nul 2>&1
if %errorlevel%==0 (
    start "" pyw -3 "%LCD_DIR%z10_lcd.pyw"
    exit /b 0
)

where pythonw >nul 2>&1
if %errorlevel%==0 (
    start "" pythonw "%LCD_DIR%z10_lcd.pyw"
    exit /b 0
)

echo [ERROR] No se encontro lcd\runtime\pythonw.exe ni Python instalado en Windows.
pause
exit /b 1
