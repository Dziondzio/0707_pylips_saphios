@echo off
where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust nie jest zainstalowany. Pobierz rustup-init.exe z https://rustup.rs
  pause
  exit /b 1
)
cargo build --release
if errorlevel 1 (
  echo Budowanie nie powiodlo sie. Czy zainstalowano Build Tools for Visual Studio ^(C++^)?
  pause
  exit /b 1
)
copy /Y target\release\0707tv.exe 0707TV.exe >nul
echo Gotowe: 0707TV.exe
pause
