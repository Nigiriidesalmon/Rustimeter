# Contributing to Rustimeter

[Español](../CONTRIBUTING.md) · [Project](../README.en.md) · [User guide](GUIDE.md)

Include your Windows version, CPU or GPU family, relevant driver version and reproduction steps in bug reports. Check screenshots and hardware reports for personal information before posting.

Create a branch for each change. Include tests and update both language versions of any affected documentation. For new sensors, document requirements and distinguish missing data from a measured zero.

## Build and test

Install stable Rust for Windows x64, Visual Studio C++ build tools and the Windows SDK. Run the following in PowerShell from the repository root.

```powershell
$env:CARGO_BUILD_TARGET = 'x86_64-pc-windows-msvc'
$env:RUSTFLAGS = '-D warnings -C target-feature=+crt-static'
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
$exe = ".\target\x86_64-pc-windows-msvc\release\rustimeter.exe"
$p = Start-Process $exe -ArgumentList '--smoke-test' -Wait -PassThru
if ($p.ExitCode -ne 0) { throw "Window smoke test failed" }
```

Tests cover synthetic frame events, a local test memory mapping, configuration, hotkey registration and refresh recovery after nested Windows message loops. The smoke test uses hidden windows to exercise 18 layout and theme combinations in both languages.

## Source layout

- `window.rs` handles windows, messages and user-requested elevation. `settings.rs` shares geometry for rendering and hit testing. `config.rs` stores preferences and language. `shortcut.rs` validates and registers the global shortcut.
- `canvas.rs` draws GDI+ primitives. `hud.rs` tracks history and assembles the HUD. Layouts live in `hud/` and themes in `palette.rs`.
- `metrics.rs`, `nvidia.rs`, `sensors.rs` and `sensors/` provide readings. `fps.rs` runs the ETW session, filters events and calculates intervals.

## Reproduce screenshots

Use `$exe` from the build steps. Inspect the exported PNGs before committing them. The Cards and Minimal demos share images across languages.

```powershell
Start-Process $exe -Wait -ArgumentList '--demo','--layout','Cards','--theme','Mint','--scale','2','--snapshot','docs\demo.png'
Start-Process $exe -Wait -ArgumentList '--demo','--layout','Vibrant','--theme','Amethyst','--scale','2','--snapshot','docs\vibrant.png'
Start-Process $exe -Wait -ArgumentList '--demo','--layout','Minimal','--theme','Amber','--scale','2','--snapshot','docs\minimal.png'
Start-Process $exe -Wait -ArgumentList '--demo','--settings','--scale','2','--snapshot','docs\settings.png'
Start-Process $exe -Wait -ArgumentList '--demo','--lang','en','--layout','Vibrant','--theme','Amethyst','--scale','2','--snapshot','docs\vibrant-en.png'
Start-Process $exe -Wait -ArgumentList '--demo','--lang','en','--settings','--scale','2','--snapshot','docs\settings-en.png'
```

## Manual checks

- Drag the HUD and Settings for several seconds at each refresh rate. Open Diagnostics, wait, then dismiss it. Confirm the readings continue to update.
- Check right-click, the menu button, multiple monitors, scale changes and background opacity at 0, 50 and 100%.
- Change the layout, theme, modules and language. Relaunch and verify persistence. Try FPS and Frametime independently.
- Toggle click-through twice. Change the key, try a busy key, cancel with Esc and reset. Verify that losing a registration leaves the HUD interactive.
- With HWiNFO and WMI running, confirm that HWiNFO takes priority. Close each provider in turn and check the fallback to Windows.
- Test UAC cancellation, then elevated startup. Check the ETW providers, shortcut and normal shutdown.
- Compare frame times with a reference tool. Record the game, graphics API, display mode and sample duration. Test D3D9, DXGI and Vulkan with DxgKrnl events attributed to the foreground process.

Contributions are made under the project's [MIT license](../LICENSE).
