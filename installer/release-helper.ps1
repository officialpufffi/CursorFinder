param(
    [Parameter(Mandatory)][ValidateSet('Check', 'Stage')][string]$Action,
    [Parameter(Mandatory)][string]$Metadata,
    [string]$InstallDirectory,
    [uint32]$ParentProcessId,
    [ValidateSet('english', 'german')][string]$Language = 'english'
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
function Write-Metadata($values) {
    $lines = @('[Release]')
    foreach ($key in $values.Keys) {
        $value = [string]$values[$key]
        if ($value.Contains("`r") -or $value.Contains("`n")) { throw 'Invalid metadata.' }
        $lines += "$key=$value"
    }
    [IO.File]::WriteAllLines($Metadata, $lines, [Text.Encoding]::Unicode)
}
function Read-Metadata {
    $values = @{}
    foreach ($line in [IO.File]::ReadAllLines($Metadata)) {
        if ($line -match '^([^=]+)=(.*)$') { $values[$matches[1]] = $matches[2] }
    }
    return $values
}
function Test-Release($release) {
    if ($release.Version -notmatch '^\d{1,5}\.\d{1,5}\.\d{1,5}$') { throw 'Invalid version.' }
    $version = [version]$release.Version
    if ($version.Major -gt 65535 -or $version.Minor -gt 65535 -or $version.Build -gt 65535) { throw 'Invalid version.' }
    if ($release.URL -notmatch '^https://github\.com/officialpufffi/CursorFinder/releases/download/[^\s]+$') { throw 'Invalid download URL.' }
    if ($release.SHA256 -notmatch '^[a-fA-F0-9]{64}$') { throw 'Invalid digest.' }
    if ([long]$release.Size -le 0 -or [long]$release.Size -gt 200MB) { throw 'Invalid size.' }
}
try {
    if ($Action -eq 'Check') {
        try {
            $release = Invoke-RestMethod -Uri 'https://api.github.com/repos/officialpufffi/CursorFinder/releases/latest' -Headers @{'User-Agent'='CursorFinder-Setup';'Accept'='application/vnd.github+json'} -TimeoutSec 30
        } catch {
            if ($_.Exception.Response.StatusCode.value__ -eq 404) {
                Write-Metadata @{Status='none'}
                exit 0
            }
            throw
        }
        if ($release.draft -or $release.prerelease) { Write-Metadata @{Status='none'}; exit 0 }
        $asset = @($release.assets | Where-Object {
            $_.name -match '(?i)^CursorFinder.*-Setup\.exe$' -and $_.name -notmatch '(?i)arm64|aarch64|x86[.-]|source|linux|macos|-dev-'
        } | Sort-Object name | Select-Object -First 1)
        if ($asset.Count -ne 1) { Write-Metadata @{Status='none'}; exit 0 }
        $values = @{
            Status='available'; Version=([string]$release.tag_name -replace '^v','');
            URL=[string]$asset[0].browser_download_url;
            SHA256=([string]$asset[0].digest -replace '^sha256:',''); Size=[string]$asset[0].size
        }
        Test-Release $values
        Write-Metadata $values
        exit 0
    }
    $values = Read-Metadata
    Test-Release $values
    if ($ParentProcessId -eq 0 -or -not [IO.Path]::IsPathRooted($InstallDirectory)) { throw 'Invalid installation parameters.' }
    $folder = Join-Path ([IO.Path]::GetTempPath()) ('CursorFinder-setup-' + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $folder | Out-Null
    $setup = Join-Path $folder 'CursorFinder-Setup.exe'
    Invoke-WebRequest -UseBasicParsing -Uri $values.URL -OutFile $setup -TimeoutSec 180 -Headers @{'User-Agent'='CursorFinder-Setup'}
    if ((Get-Item -LiteralPath $setup).Length -ne [long]$values.Size) { throw 'Size mismatch.' }
    if ((Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash -ne $values.SHA256) { throw 'Digest mismatch.' }
    $info = [Diagnostics.FileVersionInfo]::GetVersionInfo($setup)
    $version = [version]$values.Version
    if ($info.FileMajorPart -ne $version.Major -or $info.FileMinorPart -ne $version.Minor -or $info.FileBuildPart -ne $version.Build) { throw 'Installer version mismatch.' }
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'handoff.ps1') -Destination (Join-Path $folder 'handoff.ps1')
    $state = Join-Path $folder 'state.xml'
    [pscustomobject]@{
        Setup=$setup; SHA256=$values.SHA256; Directory=[IO.Path]::GetFullPath($InstallDirectory);
        ParentProcessId=$ParentProcessId; Language=$Language
    } | Export-Clixml -LiteralPath $state
    $shell = Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
    $arguments = '-NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "' + (Join-Path $folder 'handoff.ps1') + '" -StateFile "' + $state + '"'
    $values.Status = 'ready'
    $values.StagingDirectory = $folder
    Write-Metadata $values
    Start-Process -FilePath $shell -ArgumentList $arguments -WindowStyle Hidden
    exit 0
} catch {
    if ($Action -eq 'Check') { Write-Metadata @{Status='offline'} }
    if ($Action -eq 'Stage' -and $folder) {
        $resolved = [IO.Path]::GetFullPath($folder)
        $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
        if ([IO.Path]::GetDirectoryName($resolved) -eq $tempRoot -and [IO.Path]::GetFileName($resolved).StartsWith('CursorFinder-setup-')) {
            Remove-Item -LiteralPath $resolved -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
    exit 1
}
