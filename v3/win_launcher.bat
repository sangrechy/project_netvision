@echo off
REM NetVision V3 - Windows launcher.
REM Finds (or builds) netvision.exe and starts it. The app asks for Administrator itself (UAC prompt).
setlocal
set "DIR=%~dp0"
set "BIN="

if exist "%DIR%netvision.exe" set "BIN=%DIR%netvision.exe"
if not defined BIN if exist "%DIR%netvision-windows-x86_64.exe" set "BIN=%DIR%netvision-windows-x86_64.exe"
if not defined BIN if exist "%DIR%target\release\netvision.exe" set "BIN=%DIR%target\release\netvision.exe"
if not defined BIN if exist "%DIR%..\netvision.exe" set "BIN=%DIR%..\netvision.exe"

if not defined BIN (
    echo [NetVision] Binary not found - trying to build from source...
    where cargo >nul 2>nul
    if errorlevel 1 (
        echo [NetVision] No netvision.exe and no Rust toolchain found.
        echo Download "netvision-windows-x86_64.exe" from GitHub Actions artifacts or Releases,
        echo put it next to this file and run it again.
        pause
        exit /b 1
    )
    pushd "%DIR%"
    cargo build --release
    if errorlevel 1 (
        echo [NetVision] Build failed.
        popd
        pause
        exit /b 1
    )
    popd
    set "BIN=%DIR%target\release\netvision.exe"
)

REM Recordings are saved in the launcher folder.
cd /d "%DIR%"
start "" "%BIN%" %*
endlocal
