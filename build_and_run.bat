@echo off
setlocal
cd /d "%~dp0"
set "PATH=%USERPROFILE%\.cargo\bin;%USERPROFILE%\Documents\mingw32\bin;%PATH%"

echo [Rust] Building Arizona Custom Launcher (Native Window + System Tray)...
cargo build --release --target i686-pc-windows-gnu

if errorlevel 1 (
    echo [ERROR] Build failed!
    pause
    exit /b 1
)

taskkill /F /IM ArizonaLauncher_Rust.exe >nul 2>&1
taskkill /F /IM arizona-custom-launcher.exe >nul 2>&1
copy /Y "target\i686-pc-windows-gnu\release\arizona-custom-launcher.exe" "ArizonaLauncher_Rust.exe" >nul
echo [Rust] Building single-file ArizonaLauncher_Standalone.exe...
rustc -O --target i686-pc-windows-gnu standalone_wrapper.rs -o ArizonaLauncher_Standalone.exe
echo [OK] Compiled successfully to ArizonaLauncher_Rust.exe and ArizonaLauncher_Standalone.exe!
powershell -NoProfile -Command "Invoke-WmiMethod -Class Win32_Process -Name Create -ArgumentList 'C:\Users\akzha\Desktop\ArizonaLauncher\ArizonaLauncher_Rust.exe', 'C:\Users\akzha\Desktop\ArizonaLauncher'" >nul

