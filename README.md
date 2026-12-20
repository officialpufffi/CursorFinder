# CursorFinder

Lost your mouse pointer? CursorFinder brings it back into view with a keyboard shortcut or a quick shake of the mouse. A small Windows utility written in Rust, currently in development.

## Getting started

Run the portable `CursorFinder.exe`, or use the Setup installer for a Start menu shortcut and a Windows uninstall entry. The installer uses `%LOCALAPPDATA%\Programs\CursorFinder` by default and does not request administrator rights. CursorFinder stays in the system tray, without a permanent taskbar icon. Right-click its tray icon and choose **Settings** to make it your own.

Setup shows the installed version and lets you choose its included version or a newer Windows release found on GitHub. The included version works offline. A selected newer installer is downloaded and verified before Setup hands over to it. Installing an older version over a newer one is blocked.

- **Keyboard activation:** press Ctrl three times by default, or choose another repeated key or a custom hotkey.
- **Shake to find:** move the mouse back and forth or in circles to activate your chosen effect. Sensitivity is adjustable.

Both offer **Pulse / Ripple**, **Spotlight**, **Crosshair**, **Orbit**, **Focus brackets**, **Magnify**, **Halo**, and **Trail**. Adjust colors, sizes, and timing, and watch the animated previews. Keyboard and shake settings are saved separately.

Magnify enlarges your current cursor, keeping its shape and colors. Keep shaking to grow it further; after a pause, it shrinks back. Effects stop when Windows hides the pointer.

Closing Settings keeps CursorFinder running. To quit, use **Quit** in the tray menu or **Quit CursorFinder** under the arrow next to the window's **Close** button.

Choose **Restart** in the same dropdown to save your settings and restart CursorFinder with Settings open.

Click the version in Settings to open the searchable HTML license overview in your browser. The portable EXE contains the full overview; a temporary HTML copy is created when you open it. The installer also includes the license files in the application folder.

Custom hotkeys still reach other applications, so choose a combination that does not conflict with shortcuts you use.

Enable **Start with Windows** under **General** to launch quietly in the tray when you sign in. If you move a portable copy, use **Use this copy** to update its startup path.

Under **General → Excluded apps**, choose an open app or browse for an executable. Effects pause only while that app is in the foreground. **Track apps**, enabled by default, remembers opened apps locally so you can add them later. Search either list, then drag an app across or select it and use the arrows. Turning tracking off stops collection and keeps the existing history.

Choose **System language**, **Deutsch**, **English**, **Español**, or **Français** from the language picker beside the appearance switch. The selection is saved and takes effect immediately.

CursorFinder can check GitHub for new releases automatically or on demand. Read the release notes, download the update, then choose **Install and restart**. Portable copies replace their EXE; installed copies run the new Setup installer. Your settings are kept. Updates require a writable application folder.

## Settings

Settings are saved in `%LOCALAPPDATA%\CursorFinder\settings.json`. Launch with `--portable` to keep them next to the executable instead.

## Building

Requires Windows, PowerShell, Git, Rust with the MSVC toolchain, and the Visual Studio C++ Build Tools with the Windows SDK.

Packaging an installer also requires Inno Setup 6.3 or newer. The installer currently targets Windows x64. The build script finds `ISCC.exe` automatically; use `-IsccPath` to specify another location.

```powershell
.\build.ps1                         # Development build
.\build.ps1 -Release                # Release build
.\build.ps1 -Release -IncludeSource # Include a source archive
.\build.ps1 -Installer              # Development build with Setup installer
```

To add a translation, copy a language JSON file in `locales/`, translate it, and rebuild. See [the translation guide](locales/README.md). Languages and flags are embedded automatically.

Builds are organized under `builds/development/<version>/` and `builds/release/<version>/`.

Release builds produce `CursorFinder.exe` and `CursorFinder-<version>-Setup.exe` in the same output folder. Development builds produce the portable EXE unless `-Installer` is specified. No portable ZIP is needed; `-IncludeSource` creates a separate source ZIP.

Updates come from GitHub Releases, with the matching download selected for your portable or installed copy. Downloads are verified before installation, and your settings are kept when updating or uninstalling.

## License

Copyright © 2026 officialpufffi. CursorFinder is licensed under [GNU GPLv3 only](LICENSE), without warranty. Dependencies and bundled fonts retain their own licenses; see [third-party notices](THIRD_PARTY_LICENSES.html).

Automatic update checks run at startup if the last check was at least five minutes ago, then every six hours while running. The last result is cached between launches. **Check for updates** checks immediately. The remaining GitHub API requests and reset countdown are refreshed when Settings opens and every five minutes while visible. Hover over the info icon for details.
