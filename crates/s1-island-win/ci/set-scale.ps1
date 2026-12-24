# Sets the primary display's scaling (100, 125, 150 … percent) without a sign-out, and
# checks that Windows really applied it. Exit 0: applied. Exit 1: this display cannot do it
# (Windows only offers the scales that fit the resolution).
#
# Uses SPI_SETLOGICALDPIOVERRIDE, the call the Settings app's scale list makes. Its argument
# is a step count relative to the display's recommended scale, so the script tries each step
# and reads the effective DPI back instead of trusting the arithmetic.
# usage: set-scale.ps1 -Percent 150      (-Percent 0 restores the recommended scale)
param([Parameter(Mandatory)][int]$Percent)
$ErrorActionPreference = 'Stop'
# CI only: this changes the display scale (and measure.ps1 captures the whole screen).
# It must never run on a person's own PC, where it would change their screen.
if ($env:GITHUB_ACTIONS -ne 'true') {
    Write-Error 'refusing to run outside GitHub Actions: this script changes the display scale'
    exit 2
}

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class S1Dpi {
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; }
    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool SystemParametersInfo(uint action, int param, IntPtr value, uint winIni);
    [DllImport("user32.dll")]
    public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")]
    public static extern IntPtr MonitorFromPoint(POINT point, uint flags);
    [DllImport("shcore.dll")]
    public static extern int GetDpiForMonitor(IntPtr monitor, int type, out uint x, out uint y);
}
"@

$SPI_SETLOGICALDPIOVERRIDE = 0x009F
# Per-monitor-v2 for this thread, so the DPI read below is the real one, not a virtual 96.
[void][S1Dpi]::SetThreadDpiAwarenessContext([IntPtr](-4))

function Get-ScalePercent {
    $origin = New-Object S1Dpi+POINT
    $monitor = [S1Dpi]::MonitorFromPoint($origin, 1)   # MONITOR_DEFAULTTOPRIMARY
    $x = 0; $y = 0
    if ([S1Dpi]::GetDpiForMonitor($monitor, 0, [ref]$x, [ref]$y) -ne 0) { throw 'GetDpiForMonitor failed' }
    [int][math]::Round($x * 100 / 96)
}

function Set-Step([int]$step) {
    [void][S1Dpi]::SystemParametersInfo($SPI_SETLOGICALDPIOVERRIDE, $step, [IntPtr]::Zero, 1)
    Start-Sleep -Milliseconds 700
    Get-ScalePercent
}

"before: $(Get-ScalePercent)%"
if ($Percent -eq 0) {
    "restored recommended: $(Set-Step 0)%"
    exit 0
}
if ((Get-ScalePercent) -eq $Percent) { "already $Percent%"; exit 0 }

$seen = @()
foreach ($step in 0, 1, 2, 3, 4, 5, 6, -1, -2, -3, -4, -5, -6) {
    $now = Set-Step $step
    $seen += "step $step -> $now%"
    if ($now -eq $Percent) { "applied $Percent% (step $step)"; exit 0 }
}
$seen
"this display does not offer $Percent%; restored recommended: $(Set-Step 0)%"
exit 1
