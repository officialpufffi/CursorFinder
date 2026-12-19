use std::{
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
};

pub fn restart() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|_| "Could not locate CursorFinder.")?;
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    Command::new(PathBuf::from(root).join("System32/WindowsPowerShell/v1.0/powershell.exe"))
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", r#"
$ErrorActionPreference = 'Stop'
$old = Get-Process -Id ([int]$env:CF_RESTART_PID) -ErrorAction SilentlyContinue
if ($null -ne $old -and -not $old.WaitForExit(120000)) { exit 1 }
$arguments = @('--show-settings')
if ($env:CF_RESTART_PORTABLE -eq '1') { $arguments += '--portable' }
Start-Process -FilePath $env:CF_RESTART_EXE -ArgumentList $arguments -WorkingDirectory (Split-Path -LiteralPath $env:CF_RESTART_EXE) -WindowStyle Hidden
"#])
        .env("CF_RESTART_EXE", exe)
        .env("CF_RESTART_PID", std::process::id().to_string())
        .env("CF_RESTART_PORTABLE", if std::env::args_os().any(|arg| arg == "--portable") { "1" } else { "0" })
        .creation_flags(0x08000000).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .spawn().map_err(|_| "Could not restart CursorFinder.".to_owned())?;
    Ok(())
}
