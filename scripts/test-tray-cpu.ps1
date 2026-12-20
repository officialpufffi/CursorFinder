param([Parameter(Mandatory=$true)][string]$Executable, [int]$Seconds = 8)
$ErrorActionPreference = 'Stop'
if (Get-Process -Name CursorFinder -ErrorAction SilentlyContinue) { throw 'Close CursorFinder before running the isolated CPU test.' }
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class TrayCpuNative {
    public delegate bool Callback(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] public static extern bool EnumWindows(Callback callback, IntPtr data);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr GetProp(IntPtr window, string name);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern bool SetProp(IntPtr window, string name, IntPtr value);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr wparam, IntPtr lparam);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int command);
}
"@
$fixture = Join-Path ([IO.Path]::GetTempPath()) ('CursorFinder-cpu-test-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $fixture | Out-Null
Copy-Item -LiteralPath (Resolve-Path -LiteralPath $Executable).Path -Destination (Join-Path $fixture 'CursorFinder.exe')
[IO.File]::WriteAllText((Join-Path $fixture 'settings.json'), '{"automatic_updates":false,"track_apps":false}')
$process = Start-Process -FilePath (Join-Path $fixture 'CursorFinder.exe') -ArgumentList '--portable --autostart' -WindowStyle Hidden -PassThru
function Measure-Cpu([string]$State) {
    $process.Refresh()
    if ($process.HasExited) { throw ('Test process exited with ' + $process.ExitCode) }
    $before = $process.TotalProcessorTime.TotalSeconds
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $Seconds
    $process.Refresh()
    if ($process.HasExited) { throw ('Test process exited with ' + $process.ExitCode) }
    $cpu = ($process.TotalProcessorTime.TotalSeconds - $before) / $clock.Elapsed.TotalSeconds * 100 / [Environment]::ProcessorCount
    Write-Output ("{0}: {1:N3}% CPU, visible={2}" -f $State, $cpu, [TrayCpuNative]::IsWindowVisible($script:window))
    if ($State -like '*tray*' -and $cpu -gt 1.0) { throw 'Unexpected sustained CPU use in tray state.' }
}
try {
    $script:window = [IntPtr]::Zero
    for ($attempt=0; $attempt -lt 60 -and $script:window -eq [IntPtr]::Zero; $attempt++) {
    Start-Sleep -Milliseconds 250
    [void][TrayCpuNative]::EnumWindows({param($handle,$data)
        $owner = [uint32]0
        [void][TrayCpuNative]::GetWindowThreadProcessId($handle,[ref]$owner)
        if ($owner -eq $process.Id -and [TrayCpuNative]::GetProp($handle,'CursorFinder.SettingsWindow') -ne [IntPtr]::Zero) { $script:window=$handle; return $false }
        return $true
    },[IntPtr]::Zero)
    }
    if ($script:window -eq [IntPtr]::Zero) { throw ('Test settings window not found; exited=' + $process.HasExited) }
    Start-Sleep -Seconds 2
    Measure-Cpu 'Startup tray'
    [void][TrayCpuNative]::SetProp($script:window,'CursorFinder.ShowSettings',[IntPtr]1)
    [void][TrayCpuNative]::ShowWindow($script:window,9)
    [void][TrayCpuNative]::PostMessage($script:window,15,[IntPtr]::Zero,[IntPtr]::Zero)
    for ($retry=0; $retry -lt 12 -and -not [TrayCpuNative]::IsWindowVisible($script:window); $retry++) {
        [void][TrayCpuNative]::ShowWindow($script:window,9)
        [void][TrayCpuNative]::PostMessage($script:window,15,[IntPtr]::Zero,[IntPtr]::Zero)
        Start-Sleep -Milliseconds 250
    }
    Start-Sleep -Seconds 2
    if (-not [TrayCpuNative]::IsWindowVisible($script:window)) { throw 'Opening Settings failed.' }
    Measure-Cpu 'Settings open'
    [void][TrayCpuNative]::ShowWindow($script:window,6)
    Start-Sleep -Seconds 1
    Measure-Cpu 'Minimized'
    [void][TrayCpuNative]::ShowWindow($script:window,9)
    Start-Sleep -Seconds 1
    [void][TrayCpuNative]::PostMessage($script:window,16,[IntPtr]::Zero,[IntPtr]::Zero)
    Start-Sleep -Seconds 1
    Measure-Cpu 'Closed to tray'
} finally {
    if (-not $process.HasExited) {
        [void][TrayCpuNative]::SetProp($script:window,'CursorFinder.Quit',[IntPtr]1)
        [void][TrayCpuNative]::PostMessage($script:window,15,[IntPtr]::Zero,[IntPtr]::Zero)
        if (-not $process.WaitForExit(5000)) { Stop-Process -Id $process.Id }
    }
    $resolved = [IO.Path]::GetFullPath($fixture)
    $temp = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
    if ($resolved.StartsWith($temp + '\CursorFinder-cpu-test-', [StringComparison]::OrdinalIgnoreCase)) { Remove-Item -LiteralPath $resolved -Recurse -Force }
}
