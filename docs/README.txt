RUSTIMETER    /    0.4.3    /    Windows x64 · MSVC

For Spanish instructions, see LEEME.txt.

Close any running copy, extract the ZIP and open rustimeter.exe. This
portable build is unsigned. You can run it without installing Rust.

SETTINGS

Right-click the HUD or select the three dots.
Choose English at the top of Settings, or start with
rustimeter.exe --lang en --settings.

Drag the header or metric labels to move the HUD. Use the arrows to
hide the header. Right-click the HUD to open Settings again.

Pick Cards, Minimal or Vibrant and one of six themes. Adjust background
opacity, scale, modules and refresh interval. Your preferences and
position are saved to %APPDATA%\Rustimeter\config.json.

Press Ctrl + Alt + F8 to toggle click-through. Select the pencil next to
Click-through key, then press a new combination. Esc cancels editing.
Reset restores the original key. Try borderless windowed mode in games.

FPS AND FRAME TIME

If Windows denies ETW access, choose Restart as administrator in Settings.
You can cancel the UAC prompt and keep using the HUD. Switch back to your
game to collect samples. The 1% low needs at least 100 frame intervals.

The HUD uses DXGI, Direct3D 9 and DxgKrnl. Vulkan coverage depends on the
driver attributing presentation events to the game. Diagnostics lists
the available providers. Hiding both FPS and Frametime stops capture.

CPU AND GPU

When external providers return no data, Windows may expose an ACPI zone labeled for the CPU. Its temperature can differ from the CPU package temperature. Generic zones are ignored. In Settings, use CPU clock to hide (--no-clock) or show (--clock) the fallback frequency.

For CPU temperature and power, run HWiNFO with Shared Memory Support,
LibreHardwareMonitor or OpenHardwareMonitor. No web server is required.
Without these tools you can still see load and, if available, frequency.

GPU readings come from the NVIDIA driver's NVML library. Rustimeter
installs no drivers. Dashes indicate missing readings.

POWERSHELL EXAMPLES

.\rustimeter.exe --lang en --settings
.\rustimeter.exe --no-fps
.\rustimeter.exe --demo --lang en --layout Vibrant --theme Amethyst
.\rustimeter.exe --report report.txt --snapshot hud.png

Demo readings are simulated. Reports and snapshots are created only
on request and replace any existing file at the specified path.

MIT license. See LICENSE and THIRD-PARTY-NOTICES.txt.

https://github.com/Nigiriidesalmon/Rustimeter

Windows startup and system tray

Extract the ZIP to a permanent folder and enable Settings → Start with Windows. Rustimeter opens when you sign in, without requesting elevation. Clear the checkbox before removing the app. If you move the executable, enable startup again from the new location.

Look for the pulse icon near the clock or under the hidden icons arrow. Click it to open Settings. Right-click it to toggle click-through or choose Exit Rustimeter. Exiting saves preferences and keeps your startup choice.
