# CursorFinder

A small Windows utility written in Rust to help you find your mouse pointer.

Currently in early development. Press Ctrl three times quickly to show a brief glowing ring around the pointer. Shake detection is still planned.

## Usage

Start `CursorFinder.exe`, then right-click its system tray icon:

- **Settings** opens the settings window.
- **Quit** closes the application.

Closing the settings window keeps the app running in the tray.
To quit from Settings, open the arrow next to **Close** and choose **Quit CursorFinder**.

Expand Keyboard activation in Settings to adjust the effect and see a compact preview. Choose a repeated key or record a custom hotkey, including modifier-only combinations such as Ctrl+Alt+Shift. Up to ten rings can have individual colors, with color presets.

Choose **Pulse**, **Spotlight**, **Crosshair**, **Orbit**, or **Focus brackets**. Spotlight offers adjustable clear-area size, dimming, and edge softness. Crosshair offers color, opacity, thickness, cursor gap, and limited or full-screen lines. Orbit adds 1 to 10 circling points with adjustable speed, trail, and size. Pulse and Orbit share individual colors and presets. Focus brackets draw rounded corners moving toward the pointer, with adjustable size, travel, width, and color. Each effect has a preview and individual reset controls. The default duration is 1000 ms.

Holding Ctrl does not count as repeated presses. Custom hotkeys are not reserved, so other applications may also respond to them.

The highlight is only shown while the Windows mouse pointer is visible, and stops if the pointer is hidden.

Settings are saved in `%LOCALAPPDATA%\CursorFinder\`. Launch with `--portable` to save them next to the executable instead.

## Building

Requires Windows, PowerShell, Git, Rust with the MSVC toolchain, and the MSVC C++ tools with the Windows SDK (from Visual Studio or the standalone Build Tools).

```powershell
.\build.ps1                         # Development build
.\build.ps1 -Release                # Release build
.\build.ps1 -Release -IncludeSource # Also include a source archive
```

Builds are saved under `builds/development/<version>/` or `builds/release/<version>/`.
