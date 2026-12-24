# S1.3 measurement: run the island host at each display scale and collect its JSON.
# For every scale: set it, launch the app (it checks the scale, times pings, holds still for
# a screenshot, drives a live resize and quits), keep stdout, summary.json and a screenshot.
#
# usage: measure.ps1 -Exe target\release\faustian-island-win.exe -Out out [-Scales 100,150,175,200]
# Exit 1 if a run failed a check. A scale the display cannot do is reported, not failed:
# look for "missing" in out\result.json.
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Out,
    [int[]]$Scales = @(100, 150, 175, 200)
)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path $Exe).Path
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path

# Windows offers 200% only on a tall display (1080 lines stop at 175%); CI virtual displays
# start small. Ask for the tallest mode first and stop at the first one that took. The size
# is read back from the video controller: Get-DisplayResolution's output is not usable text.
function Get-DisplaySize {
    $video = Get-CimInstance Win32_VideoController | Where-Object CurrentVerticalResolution | Select-Object -First 1
    "$($video.CurrentHorizontalResolution)x$($video.CurrentVerticalResolution)"
}
"display: at start $(Get-DisplaySize)"
if (Get-Command Set-DisplayResolution -ErrorAction SilentlyContinue) {
    foreach ($mode in @(2560, 1600), @(2560, 1440), @(1920, 1440), @(1920, 1200), @(1920, 1080)) {
        $want = "$($mode[0])x$($mode[1])"
        try { Set-DisplayResolution -Width $mode[0] -Height $mode[1] -Force | Out-Null } catch { "display: $want refused: $_" }
        Start-Sleep -Milliseconds 500
        $now = Get-DisplaySize
        "display: asked $want, now $now"
        if ($now -eq $want) { break }
    }
} else { 'display: Set-DisplayResolution not available, resolution left as is' }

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

$passed = @(); $failed = @(); $missing = @()
foreach ($percent in $Scales) {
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
        $failed += $percent
        Get-Content (Join-Path $dir 'stderr.txt') -Tail 40 -ErrorAction SilentlyContinue
    }
}

& (Join-Path $PSScriptRoot 'set-scale.ps1') -Percent 0 *>&1 | Out-Null
$result = [ordered]@{ passed = $passed; failed = $failed; missing = $missing }
$result | ConvertTo-Json -Compress | Set-Content (Join-Path $Out 'result.json')
"result: $($result | ConvertTo-Json -Compress)"
foreach ($percent in $missing) { "::warning::S1.3: the display could not be set to $percent%, that scale was NOT measured" }
if ($failed.Count -gt 0) { exit 1 }
