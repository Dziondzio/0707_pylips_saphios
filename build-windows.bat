@echo off
where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust nie jest zainstalowany. Pobierz rustup-init.exe z https://rustup.rs i uruchom go ponownie.
  pause
  exit /b 1
)
cargo build --release
if errorlevel 1 (
  echo Budowanie nie powiodlo sie.
  pause
  exit /b 1
)
copy /Y target\release\pylips-rs.exe pylips-rs.exe >nul
echo Gotowe: pylips-rs.exe
pause
