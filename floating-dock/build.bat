@echo off
rem ---------------------------------------------------------------------------
rem Floating Dock - one-click release build for Windows 10 (MSVC toolchain).
rem Requires: Rust from https://rustup.rs  and the MSVC build tools
rem ("Desktop development with C++" from the Visual Studio Build Tools).
rem ---------------------------------------------------------------------------
setlocal
cd /d "%~dp0"

where cargo >nul 2>nul
if errorlevel 1 (
    echo [Floating Dock] cargo was not found. Install Rust from https://rustup.rs and try again.
    exit /b 1
)

echo [Floating Dock] Building release binary (no dependencies, offline-friendly)...
cargo build --release
if errorlevel 1 (
    echo [Floating Dock] Build failed.
    exit /b 1
)

set EXE=target\release\floating-dock.exe
if not exist "%EXE%" (
    echo [Floating Dock] Expected %EXE% but it was not produced.
    exit /b 1
)

echo.
echo [Floating Dock] Done: %EXE%
echo [Floating Dock] Run it by double-clicking floating-dock.exe.
echo [Floating Dock] Optional: copy it to a permanent folder and enable
echo                "Start Floating Dock with Windows" in Settings - System.
endlocal
