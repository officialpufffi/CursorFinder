$ErrorActionPreference = 'Stop'
$source = Get-Content -LiteralPath (Join-Path $PSScriptRoot '../src/updater.rs') -Raw
$script = [regex]::Match($source, 'fn check\(\)[\s\S]*?r#"([\s\S]*?)"#').Groups[1].Value
if (-not $script) { throw 'Update check script not found.' }
$tokens = $null
$parseErrors = $null
[void][Management.Automation.Language.Parser]::ParseInput($script, [ref]$tokens, [ref]$parseErrors)
if ($parseErrors.Count) { throw ($parseErrors | Out-String) }
class FixtureException : System.Exception {
    [object]$Response
    FixtureException([int]$status, [object]$headers) {
        $this.Response = @{StatusCode=$status; Headers=$headers}
    }
}
function Invoke-WebRequest {
    param([switch]$UseBasicParsing, $Uri, $Headers, $TimeoutSec)
    $script:requests++
    $headers = @{'X-RateLimit-Remaining'='57'; 'X-RateLimit-Limit'='60'; 'X-RateLimit-Reset'='2000000000'}
    if ($script:case -eq 'limit') {
        $headers['X-RateLimit-Remaining'] = '0'
        throw [FixtureException]::new(403, $headers)
    }
    if ($script:case -eq 'missing') { throw [FixtureException]::new(404, $headers) }
    if ($script:case -eq 'offline') { throw [System.Net.WebException]::new('offline') }
    return @{Headers=$headers; Content='{"tag_name":"v0.6.3","assets":[],"draft":false,"prerelease":false}'}
}
foreach ($script:case in @('success', 'limit', 'missing', 'offline')) {
    $script:requests = 0
    $report = & ([scriptblock]::Create($script)) | ConvertFrom-Json
    if ($script:requests -ne 1) { throw 'Expected exactly one HTTP request per check.' }
    switch ($script:case) {
        'success' { if ($report.release.tag_name -ne 'v0.6.3' -or $report.rate_limit.remaining -ne 57 -or $report.error) { throw 'Success metadata missing.' } }
        'limit' { if ($report.rate_limit.remaining -ne 0 -or $report.error -notlike 'GitHub request limit reached*') { throw 'Rate limit not identified.' } }
        'missing' { if ($report.error -ne 'No published release is available on GitHub yet.') { throw '404 not identified.' } }
        'offline' { if ($report.error -notlike 'Could not check GitHub*' -or $report.rate_limit) { throw 'Offline response incorrect.' } }
    }
}
Write-Output 'Update check fixtures passed: success, rate limit, missing release, offline; one request each.'

$rateScript = [regex]::Match($source, 'fn fetch_rate_limit\(\)[\s\S]*?r#"([\s\S]*?)"#').Groups[1].Value
if (-not $rateScript) { throw 'Rate limit script not found.' }
function Invoke-RestMethod {
    param($Uri, $Headers, $TimeoutSec)
    if ($Uri -ne 'https://api.github.com/rate_limit') { throw 'Unexpected endpoint.' }
    $script:rateRequests++
    return @{resources=@{core=[pscustomobject]@{remaining=55;limit=60;reset=2000000000}}}
}
$script:rateRequests = 0
$rate = & ([scriptblock]::Create($rateScript)) | ConvertFrom-Json
if ($script:rateRequests -ne 1 -or $rate.remaining -ne 55 -or $rate.limit -ne 60 -or $rate.reset -ne 2000000000) { throw 'Rate limit metadata incorrect.' }
Write-Output 'Rate-limit status fixture passed: correct endpoint and countdown metadata.'
