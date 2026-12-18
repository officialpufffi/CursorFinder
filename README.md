# CursorFinder

A small Windows utility written in Rust to help you find your mouse pointer.

Currently in early development. The tray menu and settings window are available; cursor highlighting and shake detection are still being developed.

## Usage

Start `CursorFinder.exe`, then right-click its system tray icon:

- **Settings** opens the settings window.
- **Quit** closes the application.

Closing the settings window keeps the app running in the tray.

Settings are saved in `%LOCALAPPDATA%\CursorFinder\`. Launch with `--portable` to save them next to the executable instead.

## Building

Requires Windows, PowerShell, Git, Rust with the MSVC toolchain, and the MSVC C++ tools with the Windows SDK (from Visual Studio or the standalone Build Tools).

```powershell
.\build.ps1                         # Development build
.\build.ps1 -Release                # Release build
.\build.ps1 -Release -IncludeSource # Also include a source archive
```

Builds are saved under `builds/development/<version>/` or `builds/release/<version>/`.
