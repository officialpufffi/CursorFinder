use serde::Deserialize;
use std::{
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

pub const RELEASES: &str = "https://github.com/officialpufffi/CursorFinder/releases";

#[derive(Clone, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
    pub digest: Option<String>,
}

#[derive(Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub assets: Vec<Asset>,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
}

impl Release {
    pub fn asset(&self) -> Option<&Asset> {
        self.asset_for(installation_dir().is_some())
    }

    fn asset_for(&self, installed: bool) -> Option<&Asset> {
        let arch = std::env::consts::ARCH;
        self.assets
            .iter()
            .filter(|asset| {
                let name = asset.name.to_ascii_lowercase();
                let correct_arch = match arch {
                    "x86_64" => {
                        !name.contains("arm64")
                            && !name.contains("aarch64")
                            && !name.contains("x86.")
                            && !name.contains("x86-")
                    }
                    "aarch64" => name.contains("arm64") || name.contains("aarch64"),
                    "x86" => name.contains("x86.") || name.contains("x86-"),
                    _ => false,
                };
                correct_arch
                    && name.starts_with("cursorfinder")
                    && (!installed || name.ends_with(".exe"))
                    && (name.contains("setup") || name.contains("installer")) == installed
                    && !["source", "linux", "macos"]
                        .iter()
                        .any(|part| name.contains(part))
                    && (name.ends_with(".exe") || name.ends_with(".zip"))
            })
            .min_by_key(|asset| !asset.name.to_ascii_lowercase().ends_with(".exe"))
    }
}

pub(crate) fn installation_dir() -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let wide = |value: &str| value.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let key = wide("Software\\CursorFinder");
    let name = wide("InstallPath");
    let mut length = 0;
    if unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut length,
        )
    } != 0
        || length == 0
        || length > 65536
    {
        return None;
    }
    let mut value = vec![0_u16; length as usize / 2 + 1];
    if unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            value.as_mut_ptr().cast(),
            &mut length,
        )
    } != 0
    {
        return None;
    }
    let end = value
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(value.len());
    let path = PathBuf::from(String::from_utf16(&value[..end]).ok()?);
    let current = std::env::current_exe().ok()?;
    let registered = path.canonicalize().ok()?;
    let actual = current.parent()?.canonicalize().ok()?;
    registered
        .to_string_lossy()
        .eq_ignore_ascii_case(&actual.to_string_lossy())
        .then_some(path)
}

pub fn version(text: &str) -> Option<[u64; 3]> {
    let text = text.trim().trim_start_matches('v');
    let core = text.split_once('+').map_or(text, |(core, _)| core);
    let mut parts = core.split('.');
    let value = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(value)
}

enum Event {
    Checked(Result<Option<Release>, String>),
    Downloaded(Result<PathBuf, String>),
}

pub struct Client {
    pub release: Option<Release>,
    pub error: Option<String>,
    pub status: &'static str,
    pub ready: Option<PathBuf>,
    receiver: Option<Receiver<Event>>,
    last_check: Option<Instant>,
}

impl Default for Client {
    fn default() -> Self {
        let error = std::env::current_exe().ok().and_then(|path| {
            let marker = PathBuf::from(format!("{}.update-error", path.display()));
            if marker.is_file() {
                let _ = std::fs::remove_file(marker);
                Some("The update could not be installed. Please try again.".to_owned())
            } else {
                None
            }
        });
        let last_check = error.as_ref().map(|_| Instant::now());
        Self {
            release: None,
            error,
            status: "",
            ready: None,
            receiver: None,
            last_check,
        }
    }
}

impl Client {
    pub fn busy(&self) -> bool {
        self.receiver.is_some()
    }

    pub fn tick(&mut self, ctx: &eframe::egui::Context, automatic: bool) {
        if let Some(receiver) = &self.receiver {
            if let Ok(event) = receiver.try_recv() {
                self.receiver = None;
                match event {
                    Event::Checked(Ok(release)) => {
                        self.status = if release.is_some() {
                            "A new version is available"
                        } else {
                            "You are up to date."
                        };
                        self.release = release;
                        self.ready = None;
                    }
                    Event::Downloaded(Ok(path)) => {
                        self.ready = Some(path);
                        self.status = "Ready to install.";
                    }
                    Event::Checked(Err(error))
                        if error == "No published release is available on GitHub yet." =>
                    {
                        self.status = "No published release is available on GitHub yet.";
                    }
                    Event::Checked(Err(error)) | Event::Downloaded(Err(error)) => {
                        self.status = "";
                        self.error = Some(error);
                    }
                }
            }
        }
        if automatic
            && !self.busy()
            && self.ready.is_none()
            && self
                .last_check
                .is_none_or(|time| time.elapsed() >= Duration::from_secs(86400))
        {
            self.check(ctx);
        }
        ctx.request_repaint_after(Duration::from_secs(if self.busy() { 1 } else { 60 }));
    }

    pub fn check(&mut self, ctx: &eframe::egui::Context) {
        if self.busy() {
            return;
        }
        self.error = None;
        self.status = "Checking for updates...";
        self.last_check = Some(Instant::now());
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = sender.send(Event::Checked(check()));
            ctx.request_repaint();
        });
    }

    pub fn download(&mut self, ctx: &eframe::egui::Context) {
        if self.busy() {
            return;
        }
        let Some(asset) = self.release.as_ref().and_then(Release::asset).cloned() else {
            return;
        };
        self.error = None;
        self.status = "Downloading update...";
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = sender.send(Event::Downloaded(download(&asset)));
            ctx.request_repaint();
        });
    }
}

fn powershell(script: &str) -> Command {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let mut command =
        Command::new(PathBuf::from(root).join("System32/WindowsPowerShell/v1.0/powershell.exe"));
    command.args([
        "-NoLogo",
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        script,
    ]);
    command.creation_flags(0x08000000).stdin(Stdio::null());
    command
}

fn check() -> Result<Option<Release>, String> {
    let output = powershell(r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
try {
    $release = Invoke-RestMethod -Uri 'https://api.github.com/repos/officialpufffi/CursorFinder/releases/latest' -Headers @{'User-Agent'='CursorFinder';'Accept'='application/vnd.github+json'} -TimeoutSec 30
    $release | ConvertTo-Json -Depth 10 -Compress
} catch {
    if ($_.Exception.Response.StatusCode.value__ -eq 404) { Write-Output 'null'; exit 0 }
    exit 1
}
"#).output().map_err(|_| "Could not start the update check.".to_owned())?;
    if !output.status.success() {
        return Err("Could not check GitHub. Check your connection and try again later.".into());
    }
    let release: Option<Release> = serde_json::from_slice(&output.stdout)
        .map_err(|_| "GitHub returned an invalid release.".to_owned())?;
    let Some(release) = release else {
        return Err("No published release is available on GitHub yet.".into());
    };
    let latest =
        version(&release.tag_name).ok_or("The release tag must use vMAJOR.MINOR.PATCH.")?;
    let current = version(env!("CARGO_PKG_VERSION")).ok_or("Invalid application version.")?;
    Ok((!release.draft && !release.prerelease && latest > current).then_some(release))
}

fn download(asset: &Asset) -> Result<PathBuf, String> {
    let installed = installation_dir().is_some();
    if !asset
        .browser_download_url
        .starts_with("https://github.com/officialpufffi/CursorFinder/releases/download/")
        || asset.size == 0
        || asset.size > 200 * 1024 * 1024
    {
        return Err("The release download is invalid.".into());
    }
    let hash = asset
        .digest
        .as_deref()
        .and_then(|value| value.strip_prefix("sha256:"))
        .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or("This release has no SHA-256 digest. Upload the Windows asset again on GitHub.")?;
    let folder = std::env::temp_dir().join(format!(
        "CursorFinder-update-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    std::fs::create_dir(&folder).map_err(|_| "Could not create the update folder.")?;
    let output = powershell(r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
try {
    $archive = Join-Path $env:CF_UPDATE_FOLDER 'download'
    Invoke-WebRequest -UseBasicParsing -Uri $env:CF_UPDATE_URL -OutFile $archive -TimeoutSec 180 -Headers @{'User-Agent'='CursorFinder'}
    if ((Get-Item -LiteralPath $archive).Length -ne [long]$env:CF_UPDATE_SIZE) { throw 'size' }
    if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $env:CF_UPDATE_HASH) { throw 'hash' }
    $exe = Join-Path $env:CF_UPDATE_FOLDER 'CursorFinder.exe'
    if ($env:CF_UPDATE_ZIP -eq '1') {
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $zip = [IO.Compression.ZipFile]::OpenRead($archive)
        try {
            $entries = @($zip.Entries | Where-Object { $_.Name -ieq 'CursorFinder.exe' })
            if ($entries.Count -ne 1 -or $entries[0].Length -gt 200MB) { throw 'archive' }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entries[0], $exe)
        } finally { $zip.Dispose() }
    } else { Move-Item -LiteralPath $archive -Destination $exe }
    exit 0
} catch { exit 1 }
"#).env("CF_UPDATE_FOLDER", &folder).env("CF_UPDATE_URL", &asset.browser_download_url)
        .env("CF_UPDATE_HASH", hash).env("CF_UPDATE_SIZE", asset.size.to_string())
        .env("CF_UPDATE_ZIP", if asset.name.to_ascii_lowercase().ends_with(".zip") { "1" } else { "0" })
        .output().map_err(|_| "Could not start the update download.")?;
    let exe = folder.join("CursorFinder.exe");
    if !output.status.success() {
        let _ = std::fs::remove_dir_all(&folder);
        return Err("Could not download or verify the update. Please try again.".into());
    }
    let bytes = std::fs::read(&exe).map_err(|_| "Could not read the downloaded update.")?;
    let pe = bytes
        .get(60..64)
        .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
        .map(u32::from_le_bytes)
        .unwrap_or(0) as usize;
    let machine = match std::env::consts::ARCH {
        "x86_64" => 0x8664_u16,
        "aarch64" => 0xaa64,
        "x86" => 0x14c,
        _ => 0,
    };
    if bytes.get(..2) != Some(b"MZ")
        || bytes.get(pe..pe.saturating_add(4)) != Some(b"PE\0\0")
        || (!installed
            && bytes.get(pe.saturating_add(4)..pe.saturating_add(6))
                != Some(machine.to_le_bytes().as_slice()))
    {
        let _ = std::fs::remove_dir_all(&folder);
        return Err("The update does not match this Windows architecture.".into());
    }
    if installed {
        let setup = folder.join("CursorFinder-Setup.exe");
        std::fs::rename(&exe, &setup).map_err(|_| "Could not prepare the update installer.")?;
        Ok(setup)
    } else {
        Ok(exe)
    }
}

pub fn install(path: &Path) -> Result<(), String> {
    let target = std::env::current_exe().map_err(|_| "Could not locate CursorFinder.")?;
    let folder = target
        .parent()
        .ok_or("Could not locate the application folder.")?;
    let probe = folder.join(format!(".cursorfinder-update-{}", std::process::id()));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .map_err(|_| {
            "The application folder is not writable. Move CursorFinder to a writable folder first."
        })?;
    let _ = std::fs::remove_file(probe);
    powershell(r#"
$ErrorActionPreference = 'Stop'
$target = $env:CF_UPDATE_TARGET
$backup = $target + '.backup-' + [Guid]::NewGuid().ToString('N')
$staged = $target + '.new-' + [Guid]::NewGuid().ToString('N')
$replaced = $false
try {
    $old = Get-Process -Id ([int]$env:CF_UPDATE_PID) -ErrorAction SilentlyContinue
    if ($null -ne $old) { if (-not $old.WaitForExit(120000)) { exit 1 } }
    if ($env:CF_UPDATE_INSTALLED -eq '1') {
        $directory = Split-Path -LiteralPath $target
        $arguments = @('/SILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/SP-', ('/DIR="' + $directory + '"'), ('/LOG="' + $target + '.update.log"'))
        $setup = Start-Process -FilePath $env:CF_UPDATE_FILE -ArgumentList $arguments -WindowStyle Hidden -Wait -PassThru
        if ($setup.ExitCode -ne 0) { throw 'Installer failed.' }
    } else {
    Copy-Item -LiteralPath $env:CF_UPDATE_FILE -Destination $staged
    for ($attempt = 0; $attempt -lt 20; $attempt++) {
        try { [IO.File]::Replace($staged, $target, $backup); break }
        catch { if ($attempt -eq 19) { throw }; Start-Sleep -Milliseconds 200 }
    }
    $replaced = $true
    }
    if ($env:CF_UPDATE_PORTABLE -eq '1') { Start-Process -FilePath $target -ArgumentList '--portable' -WorkingDirectory (Split-Path -LiteralPath $target) -WindowStyle Hidden }
    else { Start-Process -FilePath $target -WorkingDirectory (Split-Path -LiteralPath $target) -WindowStyle Hidden }
    Remove-Item -LiteralPath $backup -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $env:CF_UPDATE_FILE -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath ($target + '.update-error') -ErrorAction SilentlyContinue
} catch {
    if ($replaced -and (Test-Path -LiteralPath $backup)) { [IO.File]::Replace($backup, $target, $staged) }
    Set-Content -LiteralPath ($target + '.update-error') -Value 'Update failed.'
    if ($env:CF_UPDATE_PORTABLE -eq '1') { Start-Process -FilePath $target -ArgumentList '--portable' -WindowStyle Hidden }
    else { Start-Process -FilePath $target -WindowStyle Hidden }
} finally {
    Remove-Item -LiteralPath $staged -ErrorAction SilentlyContinue
}
"#).env("CF_UPDATE_TARGET", target).env("CF_UPDATE_FILE", path)
        .env("CF_UPDATE_PID", std::process::id().to_string())
        .env("CF_UPDATE_INSTALLED", if installation_dir().is_some() { "1" } else { "0" })
        .env("CF_UPDATE_PORTABLE", if std::env::args_os().any(|arg| arg == "--portable") { "1" } else { "0" })
        .stdout(Stdio::null()).stderr(Stdio::null()).spawn()
        .map_err(|_| "Could not start the update installer.")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_numeric_and_require_a_stable_tag() {
        assert!(version("v0.10.0") > version("0.9.9"));
        assert_eq!(version("v1.2.3+build"), Some([1, 2, 3]));
        for invalid in ["1.2", "1.2.3.4", "v1.2.3-beta", "main"] {
            assert_eq!(version(invalid), None);
        }
    }

    #[test]
    fn matching_edition_is_selected_without_selecting_source_assets() {
        let release: Release = serde_json::from_value(serde_json::json!({
            "tag_name": "v9.0.0", "assets": [
                {"name":"CursorFinder-source.zip","browser_download_url":"","size":1},
                {"name":"CursorFinder-setup.exe","browser_download_url":"","size":1},
                {"name":"CursorFinder.exe","browser_download_url":"","size":1}
            ]
        }))
        .unwrap();
        if std::env::consts::ARCH == "x86_64" {
            assert_eq!(release.asset_for(false).unwrap().name, "CursorFinder.exe");
            assert_eq!(
                release.asset_for(true).unwrap().name,
                "CursorFinder-setup.exe"
            );
        }
    }
}
