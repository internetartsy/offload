@echo off
REM One-command setup for Windows.
REM
REM   install.bat
REM
REM Idempotent: safe to re-run. Needs Python 3.11+ on PATH
REM (https://www.python.org/downloads/ - tick "Add python.exe to PATH",
REM or: winget install Python.Python.3.12).
setlocal

cd /d "%~dp0"

where py >nul 2>nul
if %errorlevel%==0 (
    set PY=py -3
) else (
    where python >nul 2>nul
    if %errorlevel%==0 (
        set PY=python
    ) else (
        echo Python 3.11+ is missing. Install it from https://www.python.org/downloads/
        echo ^(tick "Add python.exe to PATH"^) or run: winget install Python.Python.3.12
        exit /b 1
    )
)

%PY% -c "import sys; print('python', sys.version.split()[0])"

if not exist venv (
    echo creating .\venv
    %PY% -m venv venv
)

call venv\Scripts\activate.bat

echo installing dependencies ^(this takes a minute the first time^)
pip install -q -r requirements.txt

echo.
echo Done. Start it with:
echo   venv\Scripts\python desktop.py   ^(the app window^)
echo   venv\Scripts\python app.py       ^(terminal only^)
echo.
echo Notes:
echo - WebView2 ships with Windows 10/11, so the native window just works.
findstr /b /i "bleak" requirements.txt >nul && echo - Bluetooth needs Settings -^> Privacy -^> Bluetooth switched on.
endlocal