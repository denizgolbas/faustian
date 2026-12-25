# Runs the chats-5 scene once on Windows (WebView2).
#   run-win.ps1 -Exe target\release\faustian-islands-e2e.exe -Media v2\extension\media
#               -Strings out\strings.json -Out out\scene [-Extra '--mutate','no-freeze']
# Writes <Out>\{report.json,run.jsonl,stderr.txt,exit}; exits with the binary's code.
# CI only: the app opens a real window on the runner's desktop.
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Media,
    [Parameter(Mandatory)][string]$Strings,
    [Parameter(Mandatory)][string]$Out,
    [string[]]$Extra = @()
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') {
    Write-Error 'refusing to run outside GitHub Actions: this opens a window on the desktop'
    exit 2
}
$Exe = (Resolve-Path $Exe).Path
$Media = (Resolve-Path $Media).Path
$Strings = (Resolve-Path $Strings).Path
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$runArgs = @('--pages', $Media, '--strings', $Strings, '--out', $Out, '--exit-after-ms', '420000') + $Extra
$p = Start-Process -FilePath $Exe -ArgumentList $runArgs -PassThru -NoNewWindow `
    -RedirectStandardOutput (Join-Path $Out 'run.jsonl') -RedirectStandardError (Join-Path $Out 'stderr.txt')
# Keep the handle: without it ExitCode is empty after the process ends.
$null = $p.Handle
if (-not $p.WaitForExit(480000)) {
    Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    $code = 'timeout'
} else {
    $code = $p.ExitCode
}
Set-Content -Path (Join-Path $Out 'exit') -Value $code
foreach ($line in (Get-Content (Join-Path $Out 'run.jsonl') -ErrorAction SilentlyContinue)) {
    if ($line -notmatch '"event":"check"') { continue }
    $check = $line | ConvertFrom-Json
    if ($check.pass) { Write-Host "PASS $($check.name)" } else { Write-Host "FAIL $($check.name)" }
}
Write-Host "-- exit $code"
if ("$code" -ne '0') { Get-Content (Join-Path $Out 'stderr.txt') -Tail 20 -ErrorAction SilentlyContinue | Write-Host }
# WebView2's processes must be gone before the next run is measured.
Start-Sleep -Seconds 2
if ("$code" -eq 'timeout') { exit 3 }
exit $code
