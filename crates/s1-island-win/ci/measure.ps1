# S1.3 measurement: run the island host at each display scale and collect its JSON.
# For every scale: set it, launch the app (it checks the scale, times pings, holds still for
# a screenshot, drives a live resize and quits), keep stdout, summary.json and a screenshot.
#
# usage: measure.ps1 -Exe target\release\faustian-island-win.exe -Out out
#            [-Scales 100,150,200] [-Extra 175]
# Exit 1 if a run at one of -Scales failed a check (wrong scale, island not on its slot, no
# page). Reported in out\result.json and as warnings, but not failed:
#   - "missing": a scale the display cannot do,
#   - "extra_failed": a failed run at one of the -Extra scales,
#   - "lag_failed": a run whose resize lag was over the gate (timing on a shared VM).
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Out,
    [int[]]$Scales = @(100, 150, 200),
    [int[]]$Extra = @(175)
)
$ErrorActionPreference = 'Stop'
# CI only: this changes the display scale (and measure.ps1 captures the whole screen).
# It must never run on a person's own PC, where it would change their screen.
if ($env:GITHUB_ACTIONS -ne 'true') {
    Write-Error 'refusing to run outside GitHub Actions: this script changes the display scale'
    exit 2
}
$Exe = (Resolve-Path $Exe).Path
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path

# Windows offers 200% only on a tall display (1080 lines stop at 175%, 768 lines at 125%); CI
# virtual displays start small. Switch to the tallest mode the display driver lists.
# Win32 directly: Set-DisplayResolution exists only on Windows Server.
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class S1Display {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Ansi)]
    public struct DEVMODE {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmDeviceName;
        public short dmSpecVersion, dmDriverVersion, dmSize, dmDriverExtra;
        public int dmFields, dmPositionX, dmPositionY, dmDisplayOrientation, dmDisplayFixedOutput;
        public short dmColor, dmDuplex, dmYResolution, dmTTOption, dmCollate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmFormName;
        public short dmLogPixels;
        public int dmBitsPerPel, dmPelsWidth, dmPelsHeight, dmDisplayFlags, dmDisplayFrequency;
        public int dmICMMethod, dmICMIntent, dmMediaType, dmDitherType, dmReserved1, dmReserved2;
        public int dmPanningWidth, dmPanningHeight;
    }
    [DllImport("user32.dll", CharSet = CharSet.Ansi)]
    static extern bool EnumDisplaySettingsA(string device, int mode, ref DEVMODE devMode);
    [DllImport("user32.dll", CharSet = CharSet.Ansi)]
    static extern int ChangeDisplaySettingsA(ref DEVMODE devMode, int flags);

    static DEVMODE Empty() {
        var mode = new DEVMODE();
        mode.dmSize = (short)Marshal.SizeOf(typeof(DEVMODE));
        return mode;
    }
    public static string Current() {
        var mode = Empty();
        return EnumDisplaySettingsA(null, -1, ref mode) ? mode.dmPelsWidth + "x" + mode.dmPelsHeight : "unknown";
    }
    // Tallest 32-bit mode, widest among equals. Returns what happened, as text.
    public static string UseTallest() {
        var best = Empty(); bool found = false; int count = 0;
        for (int i = 0; ; i++) {
            var mode = Empty();
            if (!EnumDisplaySettingsA(null, i, ref mode)) break;
            count++;
            if (mode.dmBitsPerPel != 32) continue;
            if (!found || mode.dmPelsHeight > best.dmPelsHeight ||
                (mode.dmPelsHeight == best.dmPelsHeight && mode.dmPelsWidth > best.dmPelsWidth)) {
                best = mode; found = true;
            }
        }
        if (!found) return "no 32-bit mode among " + count;
        int result = ChangeDisplaySettingsA(ref best, 0);
        return "tallest of " + count + " modes is " + best.dmPelsWidth + "x" + best.dmPelsHeight + ", change returned " + result;
    }
}
"@
"display: at start $([S1Display]::Current())"
try { "display: $([S1Display]::UseTallest())" } catch { "display: mode change failed: $_" }
Start-Sleep -Seconds 2
"display: now $([S1Display]::Current())"

function Save-Screenshot([string]$path) {
    try {
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
        $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
        $bitmap.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
        $graphics.Dispose(); $bitmap.Dispose()
        "screenshot: $path"
    } catch { "screenshot failed: $_" }
}

$passed = @(); $failed = @(); $missing = @(); $extraFailed = @(); $lagFailed = @()
foreach ($percent in ($Scales + $Extra | Sort-Object)) {
    $dir = Join-Path $Out "scale-$percent"
    New-Item -ItemType Directory -Force $dir | Out-Null
    "== $percent%"
    & (Join-Path $PSScriptRoot 'set-scale.ps1') -Percent $percent *>&1 | Tee-Object (Join-Path $dir 'set-scale.txt')
    if ($LASTEXITCODE -ne 0) { $missing += $percent; continue }

    $log = Join-Path $dir 'run.jsonl'
    $scale = ($percent / 100).ToString([cultureinfo]::InvariantCulture)
    $arguments = @('--expect-scale', $scale, '--hold-ms', '3000', '--exit-after-ms', '90000',
                   '--out', (Join-Path $dir 'summary.json'))
    $process = Start-Process -FilePath $Exe -ArgumentList $arguments -PassThru -NoNewWindow `
        -RedirectStandardOutput $log -RedirectStandardError (Join-Path $dir 'stderr.txt')
    $null = $process.Handle   # keeps ExitCode readable after the process ends

    # The app prints "holding" when the island is up and still: take the picture then.
    for ($i = 0; $i -lt 300 -and -not $process.HasExited; $i++) {
        if ((Test-Path $log) -and (Select-String -Path $log -Pattern '"event":"holding"' -Quiet)) {
            Start-Sleep -Milliseconds 800
            Save-Screenshot (Join-Path $dir 'screen.png')
            break
        }
        Start-Sleep -Milliseconds 200
    }
    if (-not $process.WaitForExit(120000)) { $process.Kill(); "timed out, killed" }
    Get-Content $log -ErrorAction SilentlyContinue
    "exit code: $($process.ExitCode)"
    if ($process.ExitCode -eq 0) { $passed += $percent } else {
        if ($Extra -contains $percent) { $extraFailed += $percent } else { $failed += $percent }
        Get-Content (Join-Path $dir 'stderr.txt') -Tail 40 -ErrorAction SilentlyContinue
    }
    try {
        $summary = Get-Content (Join-Path $dir 'summary.json') -Raw | ConvertFrom-Json
        if ($summary.lag_ok -eq $false) { $lagFailed += $percent }
    } catch { "no readable summary.json for $percent%" }
}

& (Join-Path $PSScriptRoot 'set-scale.ps1') -Percent 0 *>&1 | Out-Null
$result = [ordered]@{ passed = $passed; failed = $failed; missing = $missing; extra_failed = $extraFailed; lag_failed = $lagFailed }
$result | ConvertTo-Json -Compress | Set-Content (Join-Path $Out 'result.json')
"result: $($result | ConvertTo-Json -Compress)"
foreach ($percent in $missing) { "::warning::S1.3: the display could not be set to $percent%, that scale was NOT measured" }
foreach ($percent in $extraFailed) { "::warning::S1.3: the run at $percent% (extra scale) failed a check" }
foreach ($percent in $lagFailed) { "::warning::S1.3: resize lag at $percent% was over the gate (p95 > 2 display frames)" }
if ($failed.Count -gt 0) { exit 1 }
