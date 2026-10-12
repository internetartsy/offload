@echo off
REM One-command build for Windows.
REM
REM   packaging\build.bat          fast dev build (no UPX, reuses cache)
REM   packaging\build.bat release  small release build (UPX on, clean)
REM
REM Output: dist\Offload\Offload.exe and dist\Offload-windows.zip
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

REM The React UI. Skipped (keeping the last build in static\app) when npm is absent.
where npm >nul 2>nul
if %errorlevel%==0 (
    pushd web
    if not exist node_modules call npm ci --no-audit --no-fund
    call npm run build --silent
    popd
) else (
    echo -^> npm not found; packaging the existing static\app bundle
)

python -m pytest tests -q -p no:cacheprovider
if errorlevel 1 exit /b 1
python -m PyInstaller packaging\offload.spec --noconfirm --log-level WARN
if errorlevel 1 exit /b 1

REM A shareable archive next to the app.
powershell -NoProfile -Command "Compress-Archive -Force -Path 'dist\Offload' -DestinationPath 'dist\Offload-windows.zip'"

REM The setup wizard people download, when Inno Setup 6 is installed
REM (winget install JRSoftware.InnoSetup, or choco install innosetup).
where iscc >nul 2>nul
if %errorlevel%==0 (
    iscc /Q packaging\installer.iss
    if errorlevel 1 exit /b 1
    echo -^> dist\Offload-Setup.exe
) else (
    echo -^> Inno Setup not found: made dist\Offload-windows.zip only
)

echo.
echo Built:
dir /b dist
endlocal