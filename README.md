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

Enable **Start with Windows** under **General** to launch quietly in the tray when you sign in. If you move a portable copy, use **Use this copy** to update its startup path.

Under **General → Excluded apps**, choose an open app or browse for an executable. Effects pause only while that app is in the foreground. **Track apps**, enabled by default, remembers opened apps locally so you can add them later. Search either list, then drag an app across or select it and use the arrows. Turning tracking off stops collection and keeps the existing history.

Choose **System language**, **English**, or **Deutsch** from the language picker beside the appearance switch. The selection is saved and takes effect immediately.

CursorFinder can check GitHub for new releases automatically or on demand. Read the release notes, download the update, then choose **Install and restart**. Your settings are kept. Updates require a writable application folder.

## Settings

Settings are saved in `%LOCALAPPDATA%\CursorFinder\settings.json`. Launch with `--portable` to keep them next to the executable instead.

## Building

Requires Windows, PowerShell, Git, Rust with the MSVC toolchain, and the Visual Studio C++ Build Tools with the Windows SDK.

```powershell
.\build.ps1                         # Development build
.\build.ps1 -Release                # Release build
.\build.ps1 -Release -IncludeSource # Include a source archive
```

To add a translation, copy a language JSON file in `locales/`, translate it, and rebuild. See [the translation guide](locales/README.md). Languages and flags are embedded automatically.

Builds are organized under `builds/development/<version>/` and `builds/release/<version>/`.

For in-app updates, publish a GitHub Release with a tag such as `v0.5.1` and attach `CursorFinder.exe` or a Windows portable ZIP containing it. Drafts and prereleases are skipped. The download is checked against GitHub's SHA-256 digest before installation.
