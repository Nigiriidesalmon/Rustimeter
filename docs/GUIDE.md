# Rustimeter user guide

[Project](../README.en.md) · [Downloads](https://github.com/Nigiriidesalmon/Rustimeter/releases/latest) · [Contributing](CONTRIBUTING.en.md) · [Español](GUIA.md)

## First launch

Extract the Windows x64 ZIP and run `rustimeter.exe`. The portable build is unsigned. Rust is only required to build from source.

- Right-click the HUD or select **…**. Choose **English** at the top of **Ajustes**. To start directly in English, run `rustimeter.exe --lang en --settings`.
- Drag the header or a metric label to move the HUD. Try borderless windowed mode for games. Exclusive full screen may hide the overlay.
- The arrows hide the header. Right-click still opens Settings, even if you hide all the modules.
- Move the Settings window by its title. Use **Done**, **Esc** or the close icon to dismiss it. **Close HUD** exits Rustimeter. **Diagnostics** shows the current readings and providers.

## Windows startup and system tray

Extract the ZIP to a permanent folder and enable **Settings → Start with Windows**. Rustimeter opens when you sign in, without requesting elevation. Clear the checkbox before removing the app. If you move the executable, enable startup again from the new location.

Look for the pulse icon near the clock or under the hidden icons arrow. Click it to open Settings. Right-click it to toggle click-through or choose **Exit Rustimeter**. Exiting saves preferences and keeps your startup choice.

## Click-through shortcut

Press **Ctrl + Alt + F8** to let clicks reach the app underneath the HUD. Press it again to interact with the HUD. The Settings window stays interactive.

1. Open **Settings** and select the pencil next to **Click-through key**.
2. Press the new shortcut, for example **Ctrl + Shift + G**. To cancel, press **Esc**. Select **Reset** to restore the original shortcut.
3. Try the shortcut twice before returning to your game. Choose a combination you do not use in other apps. Rustimeter registers it system-wide while running.

Function keys F1 through F24 except F12 can be used on their own. Letters, digits, Insert, Delete, Home, End, Page Up, Page Down, Space, Pause and Scroll Lock require Ctrl, Alt or Shift. If Windows rejects the new combination, the previous binding stays active. If the saved binding is unavailable at startup, the HUD stays interactive.

If you forget your shortcut, check `shortcut` in `%APPDATA%\Rustimeter\config.json` or close the HUD and launch it with `--settings`. Demo mode lets you preview the editor without registering a system shortcut or saving changes.

<img src="settings-en.png" alt="English settings and the click-through key editor" width="494">

## Appearance

| Layout | Contents |
| --- | --- |
| Cards | Stacked cards, progress rings and sparklines. FPS and frame time share a card when both are visible. |
| Minimal | A horizontal bar with inline readings and a Settings button on the right. |
| Vibrant | CPU, GPU, FPS and frame time graphs plus a segmented memory bar. |

<img src="minimal.png" alt="Minimal in Amber" width="798">

<img src="vibrant-en.png" alt="Vibrant in Amethyst" width="464">

*Screenshots use simulated demo data.*

Combine each layout with **Mint**, **Amethyst**, **Amber**, **Cyan**, **Monochrome** or **Thermal**. Thermal interpolates between green, yellow and red at 45, 72 and 90 °C for temperature and 35, 70 and 95% for load. These are visual reference points shared by all devices.

Set background opacity from 0 to 100% and scale from 75 to 300% of monitor scaling. Show or hide FPS, CPU, GPU, RAM and Frametime independently. The refresh interval can be 250, 500 or 1000 ms. Individual sources may update less often.

Settings are stored in `%APPDATA%\Rustimeter\config.json` or next to the executable if APPDATA is unavailable. The app writes a temporary file before replacing your profile. Demo mode, tests and exports leave the profile unchanged. Use **Tab**, **Shift + Tab**, **Space** and arrow keys to navigate Settings and adjust sliders.

## Sensors

Rustimeter checks CPU providers in order and periodically rechecks availability.

1. **PawnIO**. Rustimeter uses official modules for supported AMD Zen and Intel CPUs. If access is denied, select **Restart as admin** in the CPU panel. Power is calculated from two energy counter readings. No driver is installed.
2. **HWiNFO**. Open Sensors and enable *Shared Memory Support*. Rustimeter reads `Global\HWiNFO_SENS_SM2` in read-only mode and discards stale readings or invalid headers.
3. **LibreHardwareMonitor**, then **OpenHardwareMonitor**. Keep the provider open. Rustimeter queries the Sensor class under `root\LibreHardwareMonitor` or `root\OpenHardwareMonitor` via COM and WMI. No web server is required.
4. **Windows**. PDH supplies CPU usage and clock speed. If usage is unavailable, the HUD uses the difference between samples of `GetSystemTimes`. The HUD estimates the average active CPU clock over each interval from the Windows reference (`~MHz`) and uncapped `% Processor Performance`. This includes boost and can differ from the peak of an individual core. If either input is missing, Diagnostics flags the fallback to `Processor Frequency`, which may stay at the nominal value.

Package power and Tctl/Tdie or package temperature are preferred. A dash indicates missing data. Rustimeter installs no drivers. External providers manage their own hardware access.

If you already use LibreHardwareMonitor's local web server, `--lhm 8085` enables an optional fallback for that session. Rustimeter only queries `127.0.0.1` when you supply the argument and other external providers have no readings.

When external providers return no data, Windows may expose an ACPI zone labeled for the CPU. Its temperature can differ from the CPU package temperature. Generic zones are ignored. In Settings, use CPU clock to hide (--no-clock) or show (--clock) the fallback frequency.

Physical RAM comes from `GlobalMemoryStatusEx`. GPU load, VRAM, power and temperature use NVML on the first available NVIDIA GPU. Model and driver determine which fields are available. Memory is displayed in GiB.

## FPS capture

ETW starts when capture is enabled and either FPS or Frametime is visible. Hiding both modules or disabling capture stops the session.

- **Error 5**. Select **Settings → Restart as administrator** to request elevation via UAC. Canceling keeps the current session open. Rustimeter does not change Windows group membership.
- **Error 183**. Check for another instance using the `Rustimeter.DXGI` session, then select **Retry capture**. On normal exit, the app only stops its own session.
- Switch back to the game after changing settings. Capture follows the foreground process. DXGI and Direct3D 9 are tracked separately. For compatible games without those events, including some Vulkan games, Rustimeter falls back to `DxgKrnl/Present_Info`. This requires the driver to attribute events to the foreground process.
- The most active swap chain is selected. Kernel events are tracked separately to avoid double counting. These figures estimate application presentation rates. Frame generation, buffering and desktop composition can affect what reaches your display.
- FPS and frame time use the last second of intervals. The **1% low** is the reciprocal of the mean of the slowest 1% of intervals in the last ten seconds, with a minimum of 100 and a maximum of 20,000 intervals. The frame time graph shows the most recent 32 intervals. Gaps longer than two seconds reset the sample.

## Command line

```powershell
.\rustimeter.exe --lang en --settings
.\rustimeter.exe --lang es --layout Minimal --theme Cyan --opacity 65 --scale 1.25
.\rustimeter.exe --compact --no-fps
.\rustimeter.exe --fps --report report.txt --snapshot hud.png
.\rustimeter.exe --demo --lang en --layout Vibrant --theme Amethyst --snapshot demo.png
```

`--snapshot` exports only the HUD. Add `--settings` to capture Settings instead. `--report` writes local diagnostics. Both replace the destination file and exit. `--demo` uses fixed readings.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| All readings appear frozen | Check for the DEMO label. Relaunch without `--demo`. In normal mode, try a 250 ms interval and close any open diagnostic dialog. |
| FPS disappears | Return focus to the game. Check capture status in Settings and available providers in Diagnostics. |
| The 1% low is missing | Wait for 100 presentation intervals from the same process. |
| Only CPU load and frequency appear | Check [sensor providers](#sensors) and confirm they report CPU package temperature and power. |
| Clicks go through the HUD | Press your [click-through shortcut](#click-through-shortcut), initially **Ctrl + Alt + F8**. |

[Report a problem](https://github.com/Nigiriidesalmon/Rustimeter/issues/new) with your Windows and Rustimeter versions and steps to reproduce it. Remove personal data from screenshots and reports first.

## Technical references

- [Microsoft · ETW sessions](https://learn.microsoft.com/windows/win32/etw/configuring-and-starting-an-event-tracing-session)
- [Microsoft · ShellExecuteW and runas](https://learn.microsoft.com/windows/win32/api/shellapi/nf-shellapi-shellexecutew)
- [Microsoft · Windows performance counters](https://learn.microsoft.com/windows/win32/api/pdh/nf-pdh-pdhaddenglishcounterw)
- [PresentMon · Event identifiers](https://github.com/GameTechDev/PresentMon/tree/main/PresentData/ETW)
- [HWiNFO](https://www.hwinfo.com/) · [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) · [OpenHardwareMonitor](https://github.com/openhardwaremonitor/openhardwaremonitor)
- [NVIDIA · NVML](https://docs.nvidia.com/deploy/nvml-api/latest/api/group__nvmlDeviceQueries.html)
