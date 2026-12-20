param()
$ErrorActionPreference = 'Stop'
$source = Get-Content -LiteralPath (Join-Path $PSScriptRoot '../src/updater.rs') -Raw
$scripts = @([regex]::Matches($source, 'r#"([\s\S]*?)"#') | ForEach-Object { $_.Groups[1].Value })
if ($scripts.Count -ne 4) { throw 'Expected check, download, install, and rate-limit scripts.' }
$restartSource = Get-Content -LiteralPath (Join-Path $PSScriptRoot '../src/lifecycle.rs') -Raw
$restartScript = [regex]::Match($restartSource, 'r#"([\s\S]*?)"#').Groups[1].Value
if (-not $restartScript) { throw 'Restart script not found.' }
foreach ($script in ($scripts + @($restartScript))) {
    $tokens = $null
    $parseErrors = $null
    [void][Management.Automation.Language.Parser]::ParseInput($script, [ref]$tokens, [ref]$parseErrors)
    if ($parseErrors.Count) { throw ($parseErrors | Out-String) }
}
$tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
$testRoot = Join-Path $tempRoot ('CursorFinder-updater-tests-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $testRoot | Out-Null
$shell = Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
$variables = @('CF_UPDATE_FOLDER', 'CF_UPDATE_URL', 'CF_UPDATE_SIZE', 'CF_UPDATE_HASH', 'CF_UPDATE_ZIP', 'CF_UPDATE_TARGET', 'CF_UPDATE_FILE', 'CF_UPDATE_PID', 'CF_UPDATE_PORTABLE', 'CF_UPDATE_INSTALLED', 'CF_RESTART_EXE', 'CF_RESTART_PID', 'CF_RESTART_PORTABLE', 'CF_TEST_SOURCE', 'CF_TEST_LOG')
$saved = @{}
foreach ($name in $variables) { $saved[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
function Invoke-Fixture([string]$name, [string]$prefix, [string]$script) {
    $file = Join-Path $testRoot ($name + '.ps1')
    [IO.File]::WriteAllText($file, $prefix + "`n" + $script)
    & $shell -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $file
    return $LASTEXITCODE
}
function Assert([bool]$condition, [string]$message) {
    if (-not $condition) { throw $message }
}
try {
    $env:CF_UPDATE_INSTALLED = '0'
    $mockDownload = @'
function Invoke-WebRequest {
    param([switch]$UseBasicParsing, $Uri, $OutFile, $TimeoutSec, $Headers)
    Copy-Item -LiteralPath $env:CF_TEST_SOURCE -Destination $OutFile
}
'@
    $payload = Join-Path $testRoot 'fixture.exe'
    [IO.File]::WriteAllText($payload, 'fixture payload')
    $env:CF_TEST_SOURCE = $payload
    $env:CF_UPDATE_URL = 'https://example.invalid/fixture'
    $env:CF_UPDATE_SIZE = [string](Get-Item -LiteralPath $payload).Length
    $env:CF_UPDATE_HASH = (Get-FileHash -LiteralPath $payload -Algorithm SHA256).Hash
    $env:CF_UPDATE_ZIP = '0'
    $env:CF_UPDATE_FOLDER = Join-Path $testRoot 'valid-download'
    New-Item -ItemType Directory -Path $env:CF_UPDATE_FOLDER | Out-Null
    Assert ((Invoke-Fixture 'valid-download' $mockDownload $scripts[1]) -eq 0) 'Valid download was rejected.'
    Assert ((Get-Content -LiteralPath (Join-Path $env:CF_UPDATE_FOLDER 'CursorFinder.exe') -Raw) -eq 'fixture payload') 'Downloaded payload changed.'
    $env:CF_UPDATE_FOLDER = Join-Path $testRoot 'bad-hash'
    New-Item -ItemType Directory -Path $env:CF_UPDATE_FOLDER | Out-Null
    $env:CF_UPDATE_HASH = '0' * 64
    Assert ((Invoke-Fixture 'bad-hash' $mockDownload $scripts[1]) -eq 1) 'Invalid digest was accepted.'
    Assert (-not (Test-Path -LiteralPath (Join-Path $env:CF_UPDATE_FOLDER 'CursorFinder.exe'))) 'Unverified executable was staged.'
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = Join-Path $testRoot 'fixture.zip'
    $zip = [IO.Compression.ZipFile]::Open($archive, [IO.Compression.ZipArchiveMode]::Create)
    try { [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $payload, 'nested/CursorFinder.exe') }
    finally { $zip.Dispose() }
    $env:CF_TEST_SOURCE = $archive
    $env:CF_UPDATE_SIZE = [string](Get-Item -LiteralPath $archive).Length
    $env:CF_UPDATE_HASH = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash
    $env:CF_UPDATE_ZIP = '1'
    $env:CF_UPDATE_FOLDER = Join-Path $testRoot 'zip-download'
    New-Item -ItemType Directory -Path $env:CF_UPDATE_FOLDER | Out-Null
    Assert ((Invoke-Fixture 'zip-download' $mockDownload $scripts[1]) -eq 0) 'ZIP download was rejected.'
    Assert ((Get-Content -LiteralPath (Join-Path $env:CF_UPDATE_FOLDER 'CursorFinder.exe') -Raw) -eq 'fixture payload') 'ZIP payload changed.'
    $env:CF_UPDATE_TARGET = Join-Path $testRoot 'installed.exe'
    $env:CF_UPDATE_FILE = Join-Path $testRoot 'new.exe'
    $env:CF_UPDATE_PID = '0'
    $env:CF_UPDATE_PORTABLE = '1'
    $env:CF_TEST_LOG = Join-Path $testRoot 'launch.txt'
    [IO.File]::WriteAllText($env:CF_UPDATE_TARGET, 'old')
    [IO.File]::WriteAllText($env:CF_UPDATE_FILE, 'new')
    $mockInstall = @'
function Get-Process { param($Id, $ErrorAction) return $null }
function Start-Process {
    param($FilePath, $ArgumentList, $WorkingDirectory, $WindowStyle)
    if ($WindowStyle -ne 'Hidden') { throw 'Expected hidden launch.' }
    Set-Content -LiteralPath $env:CF_TEST_LOG -Value "$FilePath|$ArgumentList"
}
'@
    Assert ((Invoke-Fixture 'install' $mockInstall $scripts[2]) -eq 0) 'Installation failed.'
    Assert ((Get-Content -LiteralPath $env:CF_UPDATE_TARGET -Raw) -eq 'new') 'Installation did not replace the target.'
    Assert ((Get-Content -LiteralPath $env:CF_TEST_LOG -Raw).Contains('--portable')) 'Portable flag was lost.'
    [IO.File]::WriteAllText($env:CF_UPDATE_TARGET, 'old')
    [IO.File]::WriteAllText($env:CF_UPDATE_FILE, 'new')
    $mockRollback = @'
function Get-Process { param($Id, $ErrorAction) return $null }
$script:launches = 0
function Start-Process {
    param($FilePath, $ArgumentList, $WorkingDirectory, $WindowStyle)
    $script:launches++
    if ($script:launches -eq 1) { throw 'Simulated launch failure.' }
    Set-Content -LiteralPath $env:CF_TEST_LOG -Value 'restored'
}
'@
    Assert ((Invoke-Fixture 'rollback' $mockRollback $scripts[2]) -eq 0) 'Rollback failed.'
    Assert ((Get-Content -LiteralPath $env:CF_UPDATE_TARGET -Raw) -eq 'old') 'Rollback did not restore the original.'
    Assert (Test-Path -LiteralPath ($env:CF_UPDATE_TARGET + '.update-error')) 'Rollback error was not recorded.'
    $env:CF_UPDATE_INSTALLED = '1'
    [IO.File]::WriteAllText($env:CF_UPDATE_TARGET, 'old')
    [IO.File]::WriteAllText($env:CF_UPDATE_FILE, 'setup fixture')
    $mockSetup = @'
function Get-Process { param($Id, $ErrorAction) return $null }
function Start-Process {
    param($FilePath, $ArgumentList, $WorkingDirectory, $WindowStyle, [switch]$Wait, [switch]$PassThru)
    if ($Wait -and $PassThru) {
        if ($FilePath -ne $env:CF_UPDATE_FILE) { throw 'Wrong installer.' }
        if ($ArgumentList -notcontains '/NORESTART' -or $ArgumentList -notcontains '/SILENT') { throw 'Missing setup arguments.' }
        [IO.File]::WriteAllText($env:CF_UPDATE_TARGET, 'installed new version')
        return [pscustomobject]@{ ExitCode = 0 }
    }
    Set-Content -LiteralPath $env:CF_TEST_LOG -Value "$FilePath|$ArgumentList"
}
'@
    Assert ((Invoke-Fixture 'installed-update' $mockSetup $scripts[2]) -eq 0) 'Installer update failed.'
    Assert ((Get-Content -LiteralPath $env:CF_UPDATE_TARGET -Raw) -eq 'installed new version') 'Installed edition did not use the setup path.'
    Assert ((Get-Content -LiteralPath $env:CF_TEST_LOG -Raw).Contains('--portable')) 'Installed update restart lost arguments.'
    $mockSetupFailure = @'
function Get-Process { param($Id, $ErrorAction) return $null }
function Start-Process {
    param($FilePath, $ArgumentList, $WorkingDirectory, $WindowStyle, [switch]$Wait, [switch]$PassThru)
    if ($Wait -and $PassThru) { return [pscustomobject]@{ ExitCode = 5 } }
    Set-Content -LiteralPath $env:CF_TEST_LOG -Value 'restarted after failure'
}
'@
    Assert ((Invoke-Fixture 'installer-error' $mockSetupFailure $scripts[2]) -eq 0) 'Installer failure recovery failed.'
    Assert (Test-Path -LiteralPath ($env:CF_UPDATE_TARGET + '.update-error')) 'Installer error was not recorded.'
    $env:CF_RESTART_EXE = $env:CF_UPDATE_TARGET
    $env:CF_RESTART_PID = '0'
    $env:CF_RESTART_PORTABLE = '1'
    $mockRestart = @'
function Get-Process { param($Id, $ErrorAction) return $null }
function Start-Process {
    param($FilePath, $ArgumentList, $WorkingDirectory, $WindowStyle)
    if ($WindowStyle -ne 'Hidden') { throw 'Expected hidden restart helper.' }
    Set-Content -LiteralPath $env:CF_TEST_LOG -Value ($ArgumentList -join ',')
}
'@
    Assert ((Invoke-Fixture 'restart-portable' $mockRestart $restartScript) -eq 0) 'Portable restart failed.'
    Assert ((Get-Content -LiteralPath $env:CF_TEST_LOG -Raw).Contains('--portable')) 'Portable restart lost settings mode.'
    Assert ((Get-Content -LiteralPath $env:CF_TEST_LOG -Raw).Contains('--show-settings')) 'Restart did not reopen Settings.'
    $env:CF_RESTART_PORTABLE = '0'
    Assert ((Invoke-Fixture 'restart-normal' $mockRestart $restartScript) -eq 0) 'Normal restart failed.'
    Assert (-not (Get-Content -LiteralPath $env:CF_TEST_LOG -Raw).Contains('--portable')) 'Normal restart changed settings mode.'
    Write-Output 'Updater/restart scripts passed: download verification, portable rollback, installed updates/failure recovery, restart flags and syntax.'
} finally {
    foreach ($name in $variables) { [Environment]::SetEnvironmentVariable($name, $saved[$name], 'Process') }
    $resolved = [IO.Path]::GetFullPath($testRoot)
    if ([IO.Path]::GetDirectoryName($resolved) -ne $tempRoot -or -not [IO.Path]::GetFileName($resolved).StartsWith('CursorFinder-updater-tests-')) { throw 'Unexpected test cleanup path.' }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
