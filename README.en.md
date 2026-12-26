<p align="center"><img src="assets/logo.svg" width="96" alt="Rustimeter"></p>

<h1 align="center">Rustimeter</h1>

<p align="center"><a href="README.md">Español</a> · <strong>English</strong></p>

<p align="center">
  <strong>Track PC performance while you play.</strong><br>
  A portable Windows x64 HUD written in Rust using Win32 and GDI+.
</p>

<p align="center">
  <a href="https://github.com/Nigiriidesalmon/Rustimeter/actions/workflows/windows.yml"><img alt="Windows tests" src="https://github.com/Nigiriidesalmon/Rustimeter/actions/workflows/windows.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/Nigiriidesalmon/Rustimeter/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Nigiriidesalmon/Rustimeter?color=32b991"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-607484"></a>
</p>

<p align="center">
  <a href="https://github.com/Nigiriidesalmon/Rustimeter/releases/latest"><strong>Download for Windows</strong></a> ·
  <a href="docs/GUIDE.md">User guide</a> ·
  <a href="docs/CONTRIBUTING.en.md">Contribute</a>
</p>

<table>
  <tr>
    <td align="center" width="49%">
      <strong>Cards · Mint</strong><br><br>
      <img src="docs/demo.png" width="428" alt="Cards showing FPS, 1% low, frame time, CPU, GPU and RAM">
      <br><br><strong>Vibrant · Amethyst</strong><br><br>
      <img src="docs/vibrant-en.png" width="464" alt="FPS, CPU, GPU, RAM and frame time charts in Vibrant">
    </td>
    <td align="center" width="51%">
      <strong>Settings</strong><br><br>
      <img src="docs/settings-en.png" width="494" alt="Settings for layout, theme, scale, opacity, interval, modules and shortcut">
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <strong>Minimal · Amber</strong><br><br>
      <img src="docs/minimal.png" width="798" alt="Minimal bar with the Amber theme">
    </td>
  </tr>
</table>

*These screenshots show the built-in demo with simulated readings. Click an image for a full-size preview.*

## Getting started

Run `Rustimeter-Setup-vX.Y.Z-win64.exe` for a per-user installation that preserves your preferences. **Check for updates** contacts GitHub on startup. You can disable it in Settings. **Update** verifies SHA-256 and runs the installer. To stay portable, use the ZIP.

In Settings, select “Choose metrics” to customize each module. For example, keep only °C and W for CPU. “Reset metrics” restores automatic layouts. “Check now” contacts GitHub even if startup checks are off.

1. Download the `-win64.zip` asset from [Releases](https://github.com/Nigiriidesalmon/Rustimeter/releases/latest), extract it and open `rustimeter.exe`. The portable build is unsigned. You can run it without installing Rust.
2. Right-click the HUD or select **…** and choose **English** at the top of **Ajustes**. Rustimeter saves your choice. You can also launch `rustimeter.exe --lang en --settings`.
3. Drag the header or a metric label to position the HUD. Try borderless windowed mode in games. Exclusive full screen may hide the overlay.
4. Choose the visible modules, a layout, one of six themes and a refresh interval of 250, 500 or 1000 ms.
5. Press **Ctrl + Alt + F8** to toggle click-through. To change it, select the pencil next to **Click-through key** in Settings and press your new shortcut. **Esc** cancels editing and **Reset** restores the default.

## Windows startup and system tray

Extract the ZIP to a permanent folder and enable **Settings → Start with Windows**. Rustimeter opens when you sign in, without requesting elevation. Clear the checkbox before removing the app. If you move the executable, enable startup again from the new location.

Look for the pulse icon near the clock or under the hidden icons arrow. Click it to open Settings. Right-click it to toggle click-through or choose **Exit Rustimeter**. Exiting saves preferences and keeps your startup choice.

## Available metrics

| Metric | Source and requirements |
| --- | --- |
| FPS, 1% low and frame time | ETW events from the foreground process. The 1% low requires 100 intervals. Vulkan coverage depends on the driver. |
| CPU load and clock speed | Windows counters provide CPU usage and an estimated average clock. Diagnostics flags the fallback reading. |
| CPU temperature and power | PawnIO if installed and accessible, HWiNFO with shared memory, LibreHardwareMonitor or OpenHardwareMonitor. When external providers return no data, Windows may expose an ACPI zone labeled for the CPU. Its temperature can differ from the CPU package temperature. |
| GPU load, VRAM, temperature and power | NVML on the first available NVIDIA GPU. Supported readings depend on the GPU and driver. |
| RAM | Used and total physical memory in GiB as reported by Windows. |

If Windows denies FPS capture, choose **Settings → Restart as administrator** to request access. Other metrics remain available without elevation. See [FPS capture](docs/GUIDE.md#fps-capture) and [troubleshooting](docs/GUIDE.md#troubleshooting) if readings are missing.

## Building with Rust

Rustimeter uses native windows and per-pixel transparency. It samples metrics outside the UI thread, runs without Electron or a WebView and keeps game processes untouched. It installs no drivers and sends no telemetry.

Install stable Rust for MSVC, the Visual Studio C++ build tools and the Windows SDK. Then run these commands in PowerShell.

```powershell
git clone https://github.com/Nigiriidesalmon/Rustimeter.git
cd Rustimeter
$env:CARGO_BUILD_TARGET = 'x86_64-pc-windows-msvc'
$env:RUSTFLAGS = '-D warnings -C target-feature=+crt-static'
cargo build --locked --release
.\target\x86_64-pc-windows-msvc\release\rustimeter.exe --demo --lang en --layout Vibrant --theme Amethyst
```

The [contribution guide](docs/CONTRIBUTING.en.md) covers the project structure, tests and screenshots. You can also [report a bug](https://github.com/Nigiriidesalmon/Rustimeter/issues/new) or [explore the command line](docs/GUIDE.md#command-line).

## License

[MIT](LICENSE) · [Dependency notices](THIRD-PARTY-NOTICES.txt)
