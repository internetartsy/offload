@echo off
REM One-command build of the V2 receiver for Windows.
REM
REM   packaging\build.bat          fast dev build (no UPX, reuses cache)
REM   packaging\build.bat release  small release build (UPX on, clean)
REM
REM Output: dist\Offload Receiver\Offload Receiver.exe, dist\Offload-Receiver-Setup.exe, dist\Offload-Receiver-windows.zip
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
python -m pytest tests -q -p no:cacheprovider
if errorlevel 1 exit /b 1
python -m PyInstaller packaging\receiver.spec --noconfirm --log-level WARN
if errorlevel 1 exit /b 1

REM A shareable archive next to the app.
powershell -NoProfile -Command "Compress-Archive -Force -Path 'dist\Offload Receiver' -DestinationPath 'dist\Offload-Receiver-windows.zip'"

REM The setup wizard people download, when Inno Setup 6 is installed
REM (winget install JRSoftware.InnoSetup, or choco install innosetup).
where iscc >nul 2>nul
if %errorlevel%==0 (
    iscc /Q packaging\installer.iss
    if errorlevel 1 exit /b 1
    echo -^> dist\Offload-Receiver-Setup.exe
) else (
    echo -^> Inno Setup not found: made dist\Offload-Receiver-windows.zip only
)

echo.
echo Built:
dir /b dist
endlocal
