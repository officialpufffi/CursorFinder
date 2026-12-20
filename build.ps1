[CmdletBinding()]
param(
    [switch]$Release,
    [switch]$IncludeSource,
    [switch]$Installer,
    [string]$IsccPath
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'CursorFinder builds require Windows.' }
Get-Command cargo, rustc, git -ErrorAction Stop | Out-Null
$packageInstaller = $Release -or $Installer
$installerCompiler = $null
if ($packageInstaller) {
    if ($IsccPath) {
        $installerCompiler = (Resolve-Path -LiteralPath $IsccPath -ErrorAction Stop).Path
    } else {
        $compilerCommand = Get-Command ISCC.exe -ErrorAction SilentlyContinue
        if ($compilerCommand) { $installerCompiler = $compilerCommand.Source }
        if (-not $installerCompiler) {
            foreach ($root in @(${env:ProgramFiles(x86)}, $env:ProgramFiles)) {
                if (-not $root) { continue }
                foreach ($edition in @('Inno Setup 7', 'Inno Setup 6')) {
                    $candidate = Join-Path $root "$edition\ISCC.exe"
                    if (Test-Path -LiteralPath $candidate -PathType Leaf) { $installerCompiler = $candidate; break }
                }
                if ($installerCompiler) { break }
            }
        }
    }
    if (-not $installerCompiler) { throw 'Installer packaging requires Inno Setup 6.3 or newer. Install it or pass -IsccPath. No build was started.' }
}

Push-Location -LiteralPath $PSScriptRoot
$previousBuildNumber = $env:CURSORFINDER_DEV_BUILD
try {
    $buildType = 'development'
    $profile = 'debug'
    $arguments = @('build', '--locked', '--bin', 'cursorfinder')
    if ($Release) {
        $buildType = 'release'
        $profile = 'release'
        $arguments += '--release'
    }

    if (-not (Test-Path -LiteralPath 'Cargo.lock')) {
        & cargo generate-lockfile
        if ($LASTEXITCODE -ne 0) { throw 'Dependency locking failed.' }
    }
    $metadataText = & cargo metadata --no-deps --format-version 1 --locked
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed.' }
    $metadata = ($metadataText -join "`n") | ConvertFrom-Json
    $package = $metadata.packages | Where-Object { $_.name -eq 'cursorfinder' } | Select-Object -First 1
    if ($null -eq $package) { throw 'The CursorFinder package could not be found.' }

    $buildName = "CursorFinder-$($package.version)"
    $versionFolder = Join-Path $PSScriptRoot "builds\$buildType\$($package.version)"
    $buildNumber = $null
    if (-not $Release) {
        $highestBuildNumber = 0
        if (Test-Path -LiteralPath $versionFolder) {
            foreach ($infoFile in Get-ChildItem -LiteralPath $versionFolder -Filter 'build-info.json' -Recurse -File) {
                $info = Get-Content -LiteralPath $infoFile.FullName -Raw | ConvertFrom-Json
                if ($info.PSObject.Properties.Name -contains 'buildNumber') {
                    $highestBuildNumber = [Math]::Max($highestBuildNumber, [int]$info.buildNumber)
                }
            }
        }
        $buildNumber = $highestBuildNumber + 1
        $env:CURSORFINDER_DEV_BUILD = [string]$buildNumber
    } else { $env:CURSORFINDER_DEV_BUILD = $null }
    if (-not $Release) {
        $buildName += '-dev-' + (Get-Date).ToString('yyyy-MM-dd_HH-mm-ss')
    }
    $output = Join-Path $versionFolder $buildName
    if ($Release -and (Test-Path -LiteralPath $output)) {
        throw "Release output already exists: $output. Existing releases are never overwritten."
    }
    $suffix = 2
    while (Test-Path -LiteralPath $output) {
        $output = Join-Path $versionFolder "$buildName-$suffix"
        $suffix++
    }
    $rustInfo = & rustc -vV
    if ($LASTEXITCODE -ne 0) { throw 'Could not identify the Rust toolchain.' }
    $hostLine = $rustInfo | Where-Object { $_ -match '^host: ' } | Select-Object -First 1
    if (-not $hostLine) { throw 'The Rust host target could not be found.' }
    $target = $hostLine.Substring(6).Trim()
    if ($target -notmatch '-pc-windows-msvc$') { throw 'Use a Windows MSVC Rust toolchain.' }
    if ($packageInstaller -and $target -ne 'x86_64-pc-windows-msvc') { throw 'Installer packaging currently requires the x86_64-pc-windows-msvc toolchain.' }
    $arguments += @('--target', $target)
    & cargo fetch --locked --target $target
    if ($LASTEXITCODE -ne 0) { throw 'Could not fetch the locked dependencies for the license overview.' }
    & (Join-Path $PSScriptRoot 'scripts\generate-licenses.ps1') -Target $target

    Write-Host "Building CursorFinder $($package.version) ($buildType, $target)..."
    & cargo @arguments
    if ($LASTEXITCODE -ne 0) { throw 'Build failed. No build was packaged.' }
    $executable = Join-Path $metadata.target_directory "$target\$profile\cursorfinder.exe"
    if (-not (Test-Path -LiteralPath $executable)) { throw "Executable not found: $executable" }
    $commit = $null
    $headPath = & git rev-parse --git-path HEAD
    if ($LASTEXITCODE -ne 0) { throw 'Could not inspect the Git repository.' }
    $head = (Get-Content -LiteralPath $headPath -Raw).Trim()
    if ($head.StartsWith('ref: ')) {
        & git show-ref --verify --quiet $head.Substring(5)
        if ($LASTEXITCODE -eq 0) { $commit = & git rev-parse HEAD }
    } else { $commit = $head }
    $gitStatus = & git status --porcelain --untracked-files=normal
    if ($LASTEXITCODE -ne 0) { throw 'Could not inspect the source state.' }

    $builtAt = [DateTime]::UtcNow
    New-Item -ItemType Directory -Path $output | Out-Null
    Copy-Item -LiteralPath $executable -Destination (Join-Path $output 'CursorFinder.exe')
    $installerFile = $null
    if ($packageInstaller) {
        $installerArguments = @(
            "/DAppVersion=$($package.version)",
            "/DAppExe=$(Join-Path $output 'CursorFinder.exe')",
            "/DOutputPath=$output",
            "/DPackageName=$buildName",
            (Join-Path $PSScriptRoot 'installer\CursorFinder.iss')
        )
        & $installerCompiler @installerArguments
        if ($LASTEXITCODE -ne 0) { throw 'Installer packaging failed.' }
        $installerFile = Join-Path $output "$buildName-Setup.exe"
        if (-not (Test-Path -LiteralPath $installerFile -PathType Leaf)) { throw 'The installer compiler did not produce the expected Setup executable.' }
    }
    $symbols = [IO.Path]::ChangeExtension($executable, '.pdb')
    if (-not $Release -and (Test-Path -LiteralPath $symbols)) {
        Copy-Item -LiteralPath $symbols -Destination (Join-Path $output 'CursorFinder.pdb')
    }

    if ($IncludeSource) {
        $sourceFiles = @('Cargo.toml', 'Cargo.lock', 'README.md', 'LICENSE', 'THIRD_PARTY_LICENSES.html', '.gitignore', '.gitattributes', 'build.ps1', 'build.rs')
        $sourceFiles += @(Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'vendor') -File -Force -Recurse |
            ForEach-Object { $_.FullName.Substring($PSScriptRoot.Length + 1) })
        $sourceFiles += @(Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'licenses') -File -Recurse |
            ForEach-Object { $_.FullName.Substring($PSScriptRoot.Length + 1) })
        $sourceFiles += @(Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'installer') -File -Recurse |
            ForEach-Object { $_.FullName.Substring($PSScriptRoot.Length + 1) })
        $sourceFiles += @(Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'assets') -File -Recurse |
            Where-Object { $_.Extension -in @('.png', '.ico', '.gif', '.md') } |
            ForEach-Object { $_.FullName.Substring($PSScriptRoot.Length + 1) })
        $sourceFiles += @(Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'scripts') -Filter '*.ps1' -File -Recurse |
            ForEach-Object { $_.FullName.Substring($PSScriptRoot.Length + 1) })
        $sourceFiles += @(Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'src') -Filter '*.rs' -File -Recurse |
            ForEach-Object { $_.FullName.Substring($PSScriptRoot.Length + 1) })
        $sourceFiles += @(Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'locales') -File |
            Where-Object { $_.Extension -in @('.json', '.md') } |
            ForEach-Object { $_.FullName.Substring($PSScriptRoot.Length + 1) })
        Add-Type -AssemblyName System.IO.Compression
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $archive = [IO.Compression.ZipFile]::Open(
            (Join-Path $output "CursorFinder-$($package.version)-source.zip"),
            [IO.Compression.ZipArchiveMode]::Create)
        try {
            foreach ($relativePath in $sourceFiles) {
                $fullPath = Join-Path $PSScriptRoot $relativePath
                if (Test-Path -LiteralPath $fullPath -PathType Leaf) {
                    [IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
                        $archive, $fullPath, $relativePath.Replace('\', '/'),
                        [IO.Compression.CompressionLevel]::Optimal) | Out-Null
                }
            }
        } finally { $archive.Dispose() }
    }

    [ordered]@{
        version = $package.version
        buildType = $buildType
        buildNumber = $buildNumber
        target = $target
        builtAtUtc = $builtAt.ToString('o')
        gitCommit = $commit
        uncommittedChanges = -not [string]::IsNullOrWhiteSpace(($gitStatus -join "`n"))
        includesSource = [bool]$IncludeSource
        executableSha256 = (Get-FileHash -LiteralPath (Join-Path $output 'CursorFinder.exe') -Algorithm SHA256).Hash.ToLowerInvariant()
        includesInstaller = [bool]$installerFile
        installerSha256 = if ($installerFile) { (Get-FileHash -LiteralPath $installerFile -Algorithm SHA256).Hash.ToLowerInvariant() } else { $null }
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $output 'build-info.json') -Encoding UTF8
    Write-Host "Build saved to: $output"
} finally {
    $env:CURSORFINDER_DEV_BUILD = $previousBuildNumber
    Pop-Location
}
