param()
$ErrorActionPreference = 'Stop'
$projectRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
$testRoot = Join-Path $tempRoot ('CursorFinder-installer-tests-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $testRoot | Out-Null
$stages = @()
$variables = @('CF_INSTALLER_TEST_ROOT', 'CF_INSTALLER_TEST_SOURCE', 'CF_INSTALLER_TEST_DATA', 'CF_INSTALLER_TEST_MODE', 'CF_INSTALLER_TEST_LOG')
$saved = @{}
foreach ($name in $variables) { $saved[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
$shell = Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
$runner = Join-Path $testRoot 'runner.ps1'
$metadata = Join-Path $testRoot 'release.ini'
$fixture = Join-Path $testRoot 'release.json'
$mock = @'
param([string]$Action, [string]$Metadata)
function Invoke-RestMethod {
    param($Uri, $Headers, $TimeoutSec)
    if ($env:CF_INSTALLER_TEST_MODE -eq 'offline') { throw 'Simulated network failure.' }
    Get-Content -LiteralPath $env:CF_INSTALLER_TEST_DATA -Raw | ConvertFrom-Json
}
function Invoke-WebRequest {
    param([switch]$UseBasicParsing, $Uri, $OutFile, $TimeoutSec, $Headers)
    Copy-Item -LiteralPath $env:CF_INSTALLER_TEST_SOURCE -Destination $OutFile
}
function Start-Process {
    param($FilePath, $ArgumentList, $WindowStyle)
    if ($WindowStyle -ne 'Hidden') { throw 'Unexpected helper launch.' }
    Set-Content -LiteralPath $env:CF_INSTALLER_TEST_LOG -Value $ArgumentList
}
. (Join-Path $env:CF_INSTALLER_TEST_ROOT 'installer/release-helper.ps1') -Action $Action -Metadata $Metadata -InstallDirectory (Join-Path $env:TEMP 'CursorFinder test target') -ParentProcessId 1
exit $LASTEXITCODE
'@
[IO.File]::WriteAllText($runner, $mock)
function Assert([bool]$condition, [string]$message) { if (-not $condition) { throw $message } }
function Run-Helper([string]$action) {
    & $shell -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $runner -Action $action -Metadata $metadata
    return $LASTEXITCODE
}
function Read-Metadata {
    $values = @{}
    foreach ($line in [IO.File]::ReadAllLines($metadata)) {
        if ($line -match '^([^=]+)=(.*)$') { $values[$matches[1]] = $matches[2] }
    }
    return $values
}
function Save-Fixture($data) { $data | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $fixture -Encoding UTF8 }
try {
    foreach ($file in @('release-helper.ps1', 'handoff.ps1')) {
        $tokens = $null
        $parseErrors = $null
        [void][Management.Automation.Language.Parser]::ParseFile((Join-Path $projectRoot "installer/$file"), [ref]$tokens, [ref]$parseErrors)
        Assert ($parseErrors.Count -eq 0) "Invalid syntax in $file"
    }
    $env:CF_INSTALLER_TEST_ROOT = $projectRoot
    $env:CF_INSTALLER_TEST_SOURCE = $shell
    $env:CF_INSTALLER_TEST_DATA = $fixture
    $env:CF_INSTALLER_TEST_LOG = Join-Path $testRoot 'helper-launch.txt'
    $env:CF_INSTALLER_TEST_MODE = 'normal'
    $info = [Diagnostics.FileVersionInfo]::GetVersionInfo($shell)
    $version = '{0}.{1}.{2}' -f $info.FileMajorPart, $info.FileMinorPart, $info.FileBuildPart
    $data = @{
        tag_name="v$version"; draft=$false; prerelease=$false;
        assets=@(@{
            name="CursorFinder-$version-Setup.exe";
            browser_download_url="https://github.com/officialpufffi/CursorFinder/releases/download/v$version/CursorFinder-$version-Setup.exe";
            size=(Get-Item -LiteralPath $shell).Length;
            digest=('sha256:' + (Get-FileHash -LiteralPath $shell -Algorithm SHA256).Hash)
        })
    }
    Save-Fixture $data
    Assert ((Run-Helper 'Check') -eq 0) 'Valid release check failed.'
    Assert ((Read-Metadata).Status -eq 'available') 'Valid release was not offered.'
    Assert ((Run-Helper 'Stage') -eq 0) 'Verified setup staging failed.'
    $ready = Read-Metadata
    $stages += $ready.StagingDirectory
    Assert ($ready.Status -eq 'ready') 'Setup was not ready for handoff.'
    Assert (Test-Path -LiteralPath (Join-Path $ready.StagingDirectory 'handoff.ps1')) 'Persistent handoff script missing.'
    $state = Import-Clixml -LiteralPath (Join-Path $ready.StagingDirectory 'state.xml')
    Assert ($state.Directory.EndsWith('CursorFinder test target')) 'Destination path was not preserved.'
    Assert ((Get-Content -LiteralPath $env:CF_INSTALLER_TEST_LOG -Raw).Contains('handoff.ps1')) 'Handoff helper was not requested.'
    $data.prerelease = $true
    Save-Fixture $data
    Assert ((Run-Helper 'Check') -eq 0) 'Prerelease check failed.'
    Assert ((Read-Metadata).Status -eq 'none') 'Prerelease was offered.'
    $data.prerelease = $false
    $data.assets[0].browser_download_url = 'https://example.invalid/Setup.exe'
    Save-Fixture $data
    Assert ((Run-Helper 'Check') -ne 0) 'Untrusted URL was accepted.'
    $data.assets[0].browser_download_url = "https://github.com/officialpufffi/CursorFinder/releases/download/v$version/Setup.exe"
    $data.assets[0].digest = 'sha256:' + ('0' * 64)
    Save-Fixture $data
    Assert ((Run-Helper 'Check') -eq 0) 'Digest mismatch fixture check failed.'
    Assert ((Run-Helper 'Stage') -ne 0) 'Corrupt download was accepted.'
    $env:CF_INSTALLER_TEST_MODE = 'offline'
    Assert ((Run-Helper 'Check') -ne 0) 'Offline status was not reported.'
    Assert ((Read-Metadata).Status -eq 'offline') 'Offline fallback status is missing.'
    Write-Output 'Installer helper tests passed: release selection, verified staging, persistent handoff data, prerelease rejection, URL restriction, digest rejection and offline fallback.'
} finally {
    foreach ($name in $variables) { [Environment]::SetEnvironmentVariable($name, $saved[$name], 'Process') }
    foreach ($stage in $stages) {
        $resolved = [IO.Path]::GetFullPath($stage)
        if ([IO.Path]::GetDirectoryName($resolved) -ne $tempRoot -or -not [IO.Path]::GetFileName($resolved).StartsWith('CursorFinder-setup-')) { throw 'Unexpected stage cleanup path.' }
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
    $resolved = [IO.Path]::GetFullPath($testRoot)
    if ([IO.Path]::GetDirectoryName($resolved) -ne $tempRoot -or -not [IO.Path]::GetFileName($resolved).StartsWith('CursorFinder-installer-tests-')) { throw 'Unexpected test cleanup path.' }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
