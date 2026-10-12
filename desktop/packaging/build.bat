@echo off
REM One-command build for Windows.
REM
REM   packaging\build.bat          fast dev build (no UPX, reuses cache)
REM   packaging\build.bat release  small release build (UPX on, clean)
REM
REM Output: dist\Offload\Offload.exe
setlocal

cd /d "%~dp0\.."

if "%1"=="release" (
    echo -^> release build ^(clean, UPX on^)
    rmdir /s /q build dist 2>nul
) else (
    echo -^> fast build ^(incremental, UPX off^)
    set OSMORELAY_NO_UPX=1
)

if not exist venv (
    python -m venv venv
)
call venv\Scripts\activate.bat

python -m pip install -q -r requirements.txt
python -m pytest tests -q
python -m PyInstaller packaging\offload.spec --noconfirm --log-level WARN

echo.
echo Built:
dir /b dist
endlocal