param([string]$Target = 'x86_64-pc-windows-msvc')
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$projectRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
function Encode([string]$value) { [Net.WebUtility]::HtmlEncode($value) }
function Read-Utf8([string]$path) { [IO.File]::ReadAllText($path, [Text.Encoding]::UTF8) }
Push-Location -LiteralPath $projectRoot
try {
    $metadataText = & cargo metadata --locked --offline --format-version 1 --filter-platform $Target
    if ($LASTEXITCODE -ne 0) { throw 'License inventory failed. Fetch the locked dependencies with cargo fetch first.' }
    $metadata = ($metadataText -join "`n") | ConvertFrom-Json
    $nodes = @{}
    foreach ($node in $metadata.resolve.nodes) { $nodes[$node.id] = $node }
    $seen = @{}
    $todo = New-Object 'System.Collections.Generic.Stack[string]'
    $todo.Push($metadata.resolve.root)
    while ($todo.Count -gt 0) {
        $id = $todo.Pop()
        if ($seen.ContainsKey($id)) { continue }
        $seen[$id] = $true
        foreach ($dependency in $nodes[$id].deps) { $todo.Push($dependency.pkg) }
    }
    $project = @($metadata.packages | Where-Object { $_.id -eq $metadata.resolve.root })[0]
    $packages = @($metadata.packages | Where-Object { $seen.ContainsKey($_.id) -and $_.id -ne $project.id } | Sort-Object name, version)
    $overrides = Read-Utf8 (Join-Path $projectRoot 'licenses/overrides.json') | ConvertFrom-Json
    $sections = New-Object Text.StringBuilder
    $index = New-Object Text.StringBuilder
    $inventory = @()
    foreach ($package in $packages) {
        $directory = Split-Path -LiteralPath $package.manifest_path
        $notices = @()
        $inputs = @()
        $candidates = @(Get-ChildItem -LiteralPath $directory -File -Recurse | Where-Object {
            $_.Extension -notin @('.rs','.c','.h','.cpp','.ttf','.otf','.png','.ico') -and (
                $_.Name -match '(?i)licen[cs]e|copying|notice|copyright|^ofl\.|^ufl\.' -or
                $_.FullName.Substring($directory.Length) -match '(?i)[\\/](licenses?|notices?)[\\/]' -or
                ($package.name -eq 'epaint_default_fonts' -and $_.Extension -eq '.txt')
            )
        } | Sort-Object FullName)
        foreach ($file in $candidates) {
            $relative = $file.FullName.Substring($directory.Length + 1).Replace('\','/')
            $text = Read-Utf8 $file.FullName
            if (-not [string]::IsNullOrWhiteSpace($text)) {
                $notices += @{path=$relative; text=$text}
                $inputs += $relative
            }
        }
        foreach ($entry in @($overrides | Where-Object { $_.name -eq $package.name -and $_.version -eq $package.version })) {
            $vcs = Join-Path $directory '.cargo_vcs_info.json'
            if (-not (Test-Path -LiteralPath $vcs) -or (Read-Utf8 $vcs | ConvertFrom-Json).git.sha1 -ne $entry.commit) { throw "Pinned license commit differs for $($package.name)." }
            foreach ($file in $entry.files) {
                $notices += @{path=$file.path; text=(Read-Utf8 (Join-Path $projectRoot ('licenses/' + $file.path))); url=$file.url}
                $inputs += $file.path
            }
        }
        if ($notices.Count -eq 0) { throw "No license text found for $($package.name) $($package.version). Add a reviewed entry in licenses/overrides.json." }
        $id = $package.name + '-' + $package.version
        [void]$index.AppendLine('<li><a href="#' + (Encode $id) + '">' + (Encode $package.name) + ' ' + (Encode $package.version) + '</a></li>')
        [void]$sections.AppendLine('<details class="package" id="' + (Encode $id) + '"><summary>' + (Encode $package.name) + ' <span>' + (Encode $package.version) + '</span></summary>')
        [void]$sections.AppendLine('<p>Declared license: <strong>' + (Encode $package.license) + '</strong></p>')
        if ($package.authors.Count -gt 0) { [void]$sections.AppendLine('<p>Package authors: ' + (Encode ($package.authors -join ', ')) + '</p>') }
        if ($package.repository -and $package.repository.StartsWith('https://')) {
            [void]$sections.AppendLine('<p><a href="' + (Encode $package.repository) + '">Upstream source</a></p>')
        }
        foreach ($notice in $notices) {
            [void]$sections.AppendLine('<h3>' + (Encode $notice.path) + '</h3><pre>' + (Encode $notice.text) + '</pre>')
        }
        [void]$sections.AppendLine('</details>')
        $inventory += @{name=$package.name; version=$package.version; license=$package.license; notices=$inputs}
    }
    $license = Encode (Read-Utf8 (Join-Path $projectRoot 'LICENSE'))
    $installerLicense = Encode (Read-Utf8 (Join-Path $projectRoot 'licenses/upstream/inno-setup-7.1.1/LICENSE.txt'))
    $title = 'CursorFinder ' + $project.version + ' — Licenses'
    $html = @'
<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; base-uri 'none'; connect-src 'none'">
<title>@@TITLE@@</title>
<style>
:root{color-scheme:light dark;font:16px/1.6 system-ui,sans-serif;background:#f4f6fb;color:#202b3d}body{max-width:1080px;margin:40px auto;padding:0 24px}h1{line-height:1.2}a{color:#2463c4}input,button{font:inherit;border:1px solid #9aa9bd;border-radius:8px;padding:8px 12px;background:transparent;color:inherit}input{width:min(95%,520px)}button{cursor:pointer;margin:8px 6px 12px 0}details{background:#fff;border:1px solid #d5deeb;border-radius:10px;padding:14px 18px;margin:14px 0}summary{cursor:pointer;font-weight:650}summary span{font-weight:400;color:#64748b}pre{white-space:pre-wrap;overflow-wrap:anywhere;font:13px/1.65 ui-monospace,monospace}nav ul{columns:3;padding-left:22px}nav li{break-inside:avoid}h3{font-size:14px;color:#637088}[hidden]{display:none!important}@media(max-width:700px){nav ul{columns:1}}@media(prefers-color-scheme:dark){:root{background:#0e1728;color:#e4edf9}details{background:#152339;border-color:#314766}a{color:#89b9ff}h3,summary span{color:#a7bad1}}
</style></head><body>
<h1>@@TITLE@@</h1>
<p>Copyright © 2026 officialpufffi. CursorFinder is licensed under GNU GPL version 3 only. Third-party components retain their own licenses and copyright notices.</p>
<p>CursorFinder is provided without warranty. This document contains the project license and third-party notices for the Windows target <strong>@@TARGET@@</strong>, including build dependencies and bundled fonts.</p>
<p><a href="https://github.com/officialpufffi/CursorFinder">Source code</a> · <a href="https://github.com/officialpufffi/CursorFinder/releases/tag/v@@VERSION@@">Source for this release</a></p>
<details id="project"><summary>CursorFinder — GNU GPLv3</summary><pre>@@PROJECT_LICENSE@@</pre></details>
<h2>Third-party licenses</h2><p>@@COUNT@@ dependency packages. License expressions describe upstream licensing choices; the full notices below are preserved from the packaged sources and reviewed upstream files.</p>
<label for="search">Find a library</label><br><input id="search" type="search" placeholder="Name, version, or license"><br>
<button id="expand">Expand visible licenses</button><button id="collapse">Collapse licenses</button>
<details><summary>Library index</summary><nav><ul>@@INDEX@@</ul></nav></details>
<main>@@SECTIONS@@
<details class="package" id="inno-setup"><summary>Installer — Inno Setup</summary>
<p>The CursorFinder installer is built with <a href="https://jrsoftware.org/isinfo.php">Inno Setup</a> by Jordan Russell and Martijn Laan. Thank you for providing this installation builder.</p>
<p>Inno Setup is used for the Setup installer and its uninstaller. It is not included in the portable CursorFinder executable. The license text below was supplied with Inno Setup 7.1.1.</p>
<pre>@@INSTALLER_LICENSE@@</pre></details>
</main>
<script>
const packages=[...document.querySelectorAll('.package')];
document.querySelector('#search').addEventListener('input',event=>{const query=event.target.value.trim().toLowerCase();packages.forEach(item=>{item.hidden=!item.textContent.toLowerCase().includes(query);});});
document.querySelector('#expand').addEventListener('click',()=>packages.filter(item=>!item.hidden).forEach(item=>item.open=true));
document.querySelector('#collapse').addEventListener('click',()=>packages.forEach(item=>item.open=false));
function reveal(){const target=document.getElementById(decodeURIComponent(location.hash.slice(1)));if(target&&target.matches('details')){target.hidden=false;target.open=true;target.scrollIntoView();}}
window.addEventListener('hashchange',reveal);reveal();
</script></body></html>
'@
    $html = $html.Replace('@@TITLE@@',(Encode $title)).Replace('@@TARGET@@',(Encode $Target)).Replace('@@VERSION@@',(Encode $project.version)).Replace('@@COUNT@@',[string]$packages.Count).Replace('@@INSTALLER_LICENSE@@',$installerLicense).Replace('@@PROJECT_LICENSE@@',$license).Replace('@@INDEX@@',$index.ToString()).Replace('@@SECTIONS@@',$sections.ToString())
    [IO.File]::WriteAllText((Join-Path $projectRoot 'THIRD_PARTY_LICENSES.html'), $html, [Text.UTF8Encoding]::new($false))
    $manifest = @{target=$Target; version=$project.version; cargo_lock=(Read-Utf8 (Join-Path $projectRoot 'Cargo.lock')).Replace("`r`n","`n"); packages=$inventory}
    [IO.File]::WriteAllText((Join-Path $projectRoot 'licenses/manifest.json'), ($manifest | ConvertTo-Json -Depth 10), [Text.UTF8Encoding]::new($false))
    Write-Output "Generated HTML licenses for $($packages.Count) Windows dependency packages."
} finally { Pop-Location }
