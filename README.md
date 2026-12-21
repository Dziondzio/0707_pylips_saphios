# pylips-rs

Rust + GUI (egui) port of pylips.py for Philips TVs (Saphi OS / JointSpace API on http port 1925; Android TVs need pairing).

## Run
1. Install Rust: https://rustup.rs
2. `cargo run --release`   (binary: target/release/pylips-rs[.exe])

Settings are stored in `settings.json` in the working directory.

## Usage
1. Enter the TV's IP address, press **Detect**.
2. For Android TVs (https/1926) press **Pair**, type the PIN shown on the TV, press **Confirm**.
3. Use the tabs: Remote, Ambilight, Inputs & apps, Status, Raw / commands.

## Windows
- Easiest: install Rust (rustup-init.exe from https://rustup.rs; accept the Visual Studio C++ Build Tools prompt), then double-click `build-windows.bat`. It produces `pylips-rs.exe`.
- Or push this folder to GitHub and run the "Windows build" workflow (Actions tab); download `pylips-rs.exe` from the artifacts.
Keep `settings.json` next to the .exe (it is created on first Save).
