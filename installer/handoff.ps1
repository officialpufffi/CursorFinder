param([Parameter(Mandatory)][string]$StateFile)
$ErrorActionPreference = 'Stop'
$data = $null
try {
    $data = Import-Clixml -LiteralPath $StateFile
    $old = Get-Process -Id ([int]$data.ParentProcessId) -ErrorAction SilentlyContinue
    if ($null -ne $old -and -not $old.WaitForExit(120000)) { throw 'Installer did not exit.' }
    for ($attempt = 0; $attempt -lt 50; $attempt++) {
        try { $mutex = [Threading.Mutex]::OpenExisting('Local\CursorFinder.Setup') }
        catch [Threading.WaitHandleCannotBeOpenedException] { break }
        $mutex.Dispose()
        if ($attempt -eq 49) { throw 'Previous installer is still closing.' }
        Start-Sleep -Milliseconds 100
    }
    if ((Get-FileHash -LiteralPath $data.Setup -Algorithm SHA256).Hash -ne $data.SHA256) { throw 'Digest mismatch.' }
    $arguments = @('/SKIPONLINE=1', ('/DIR="' + $data.Directory + '"'), ('/LANG=' + $data.Language))
    $process = Start-Process -FilePath $data.Setup -ArgumentList $arguments -Wait -PassThru -WindowStyle Normal
    if ($process.ExitCode -notin @(0, 2)) { throw 'Setup failed.' }
} catch {
    Add-Type -AssemblyName System.Windows.Forms
    $message = 'The downloaded installer could not be completed. Please run the original installer again.'
    if ($null -ne $data -and $data.Language -eq 'german') { $message = 'Der heruntergeladene Installer konnte nicht abgeschlossen werden. Bitte starte den ursprünglichen Installer erneut.' }
    [void][Windows.Forms.MessageBox]::Show($message, 'CursorFinder Setup')
} finally {
    $folder = [IO.Path]::GetFullPath((Split-Path -LiteralPath $StateFile))
    $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
    if ([IO.Path]::GetDirectoryName($folder) -eq $tempRoot -and [IO.Path]::GetFileName($folder).StartsWith('CursorFinder-setup-')) {
        Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue
    }
}
