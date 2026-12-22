@echo off
setlocal
set "LCD_DIR=%~dp0"

if exist "%LCD_DIR%z10_lcd.exe" (
    start "" "%LCD_DIR%z10_lcd.exe"
    exit /b 0
)

if exist "%LCD_DIR%runtime\pythonw.exe" (
    start "" "%LCD_DIR%runtime\pythonw.exe" "%LCD_DIR%z10_lcd.pyw"
    exit /b 0
)

echo [ERROR] No se encontro lcd\z10_lcd.exe.
pause
exit /b 1
