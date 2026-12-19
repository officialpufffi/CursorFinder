# CursorFinder

Lost your mouse pointer? CursorFinder brings it back into view with a keyboard shortcut or a quick shake of the mouse. A small Windows utility written in Rust, currently in development.

## Getting started

Run `CursorFinder.exe`. It stays in the system tray, without a permanent taskbar icon. Right-click its tray icon and choose **Settings** to make it your own.

- **Keyboard activation:** press Ctrl three times by default, or choose another repeated key or a custom hotkey.
- **Shake to find:** move the mouse back and forth or in circles to activate your chosen effect. Sensitivity is adjustable.

Both offer **Pulse / Ripple**, **Spotlight**, **Crosshair**, **Orbit**, **Focus brackets**, **Magnify**, **Halo**, and **Trail**. Adjust colors, sizes, and timing, and watch the animated previews. Keyboard and shake settings are saved separately.

Magnify enlarges your current cursor, keeping its shape and colors. Keep shaking to grow it further; after a pause, it shrinks back. Effects stop when Windows hides the pointer.

Closing Settings keeps CursorFinder running. To quit, use **Quit** in the tray menu or **Quit CursorFinder** under the arrow next to the window's **Close** button.

Custom hotkeys still reach other applications, so choose a combination that does not conflict with shortcuts you use.

## Settings

Settings are saved in `%LOCALAPPDATA%\CursorFinder\settings.json`. Launch with `--portable` to keep them next to the executable instead.

## Building

Requires Windows, PowerShell, Git, Rust with the MSVC toolchain, and the Visual Studio C++ Build Tools with the Windows SDK.

```powershell
.\build.ps1                         # Development build
.\build.ps1 -Release                # Release build
.\build.ps1 -Release -IncludeSource # Include a source archive
```

Builds are organized under `builds/development/<version>/` and `builds/release/<version>/`.
