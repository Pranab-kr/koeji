# Run on a Windows desktop after cargo build --workspace.
param([int]$IdleSeconds = 1, [string]$Hotkey = 'Ctrl+Alt+K')
$ErrorActionPreference = 'Stop'
$bin = Join-Path $PSScriptRoot '..\target\debug'
$cli = Join-Path $bin 'koeji.exe'
if (!('KoejiWindowProbe' -as [type])) {
    Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class KoejiWindowProbe {
    [DllImport("user32.dll")]
    public static extern IntPtr SendMessageW(IntPtr hwnd, int msg, IntPtr wp, IntPtr lp);
}
'@
}
if (Get-Process koeji-daemon,koeji-ui -ErrorAction SilentlyContinue) {
    throw 'Close existing Koeji instances before running the smoke test.'
}

function Assert-KoejiState([string]$Command, [string]$Expected) {
    $result = & $cli $Command
    if ($LASTEXITCODE -ne 0 -or $result -ne $Expected) {
        throw "$Command expected $Expected, got $result"
    }
}

function Measure-Koeji([string]$Stage) {
    Start-Sleep -Seconds $IdleSeconds
    Get-Process koeji-daemon,koeji-ui -ErrorAction SilentlyContinue | ForEach-Object {
        [PSCustomObject]@{
            Stage = $Stage
            Process = $_.Name
            WorkingSetMiB = [Math]::Round($_.WorkingSet64 / 1MB, 2)
        }
    }
}

function Wait-KoejiWindow([string]$Title) {
    for ($i = 0; $i -lt 100; $i++) {
        $ui = Get-Process koeji-ui -ErrorAction SilentlyContinue |
            Where-Object { $_.MainWindowTitle -eq $Title }
        if ($ui) { return $ui }
        Start-Sleep -Milliseconds 100
    }
    throw "Timed out waiting for $Title"
}

$daemon = Start-Process (Join-Path $bin 'koeji-daemon.exe') -ArgumentList '--simulate','--hotkey',$Hotkey -WindowStyle Hidden -PassThru
try {
    Start-Sleep -Milliseconds 500
    if ($daemon.HasExited) { throw 'Daemon failed to start. Check the shortcut.' }
    Assert-KoejiState status Idle
    Measure-Koeji 'Startup'
    $dashboard = Start-Process (Join-Path $bin 'koeji-ui.exe') -PassThru
    $window = Wait-KoejiWindow 'Koeji'
    Measure-Koeji 'Dashboard'
    if (!$window.CloseMainWindow() -or !$dashboard.WaitForExit(5000)) { throw 'Dashboard did not close' }
    Assert-KoejiState status Idle
    Measure-Koeji 'Dashboard closed'
    foreach ($cycle in 1..2) {
        Assert-KoejiState toggle Recording
        $pill = Wait-KoejiWindow 'Koeji pill'
        # WM_MOUSEACTIVATE must return MA_NOACTIVATE and still allow the click.
        $activation = [KoejiWindowProbe]::SendMessageW($pill.MainWindowHandle, 0x21, [IntPtr]::Zero, [IntPtr]1)
        if ($activation.ToInt32() -ne 3) { throw 'Pill would activate on click' }
        Assert-KoejiState toggle Ready
        Assert-KoejiState cancel Idle
        if (!$pill.WaitForExit(5000)) { throw 'Pill did not close' }
    }
    Assert-KoejiState status Idle
    Measure-Koeji 'Pill closed'
} finally {
    if ($dashboard -and !$dashboard.HasExited) { $null = $dashboard.CloseMainWindow() }
    if (!$daemon.HasExited) {
        & $cli quit | Out-Null
        if (!$daemon.WaitForExit(5000)) { throw 'Daemon did not exit' }
    }
}
