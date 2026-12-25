# Runs the S3 scenarios on Windows (WebView2), one process per run.
#   run-win.ps1 -Exe target\release\faustian-s3-chats.exe -Media v2\extension\media
#               -Strings out\strings.json -Out out [-Runs render,stream,...] [-Mutate <fault>]
# Each run writes <Out>\<run>\{report.json,run.jsonl,stderr.txt,exit}. Exit 1 if a run failed.
# CI only: the app opens a real window on the runner's desktop.
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Media,
    [Parameter(Mandatory)][string]$Strings,
    [Parameter(Mandatory)][string]$Out,
    [string[]]$Runs = @('render', 'render-style-attr', 'stream', 'switch', 'scroll', 'memory-shared', 'memory-separate', 'memory-small'),
    [string]$Mutate = '',
    [string[]]$Extra = @()
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') {
    Write-Error 'refusing to run outside GitHub Actions: this opens windows on the desktop'
    exit 2
}
$Exe = (Resolve-Path $Exe).Path
$Media = (Resolve-Path $Media).Path
$Strings = (Resolve-Path $Strings).Path
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path

$failed = 0
$rows = @()
foreach ($run in $Runs) {
    $dir = Join-Path $Out $run
    New-Item -ItemType Directory -Force $dir | Out-Null
    switch ($run) {
        'memory-shared'   { $runArgs = @('--scenario', 'memory', '--sharing', 'shared') }
        'memory-separate' { $runArgs = @('--scenario', 'memory', '--sharing', 'separate') }
        'memory-small'    { $runArgs = @('--scenario', 'memory', '--sharing', 'shared', '--chat-items', '4') }
        'render-style-attr' { $runArgs = @('--scenario', 'render', '--csp', 'style-attr') }
        default           { $runArgs = @('--scenario', $run) }
    }
    if ($Mutate) { $runArgs += @('--mutate', $Mutate) }
    $runArgs += @('--pages', $Media, '--strings', $Strings, '--out', $dir, '--exit-after-ms', '420000') + $Extra
    Write-Host "== $run"
    $p = Start-Process -FilePath $Exe -ArgumentList $runArgs -PassThru -NoNewWindow `
        -RedirectStandardOutput (Join-Path $dir 'run.jsonl') -RedirectStandardError (Join-Path $dir 'stderr.txt')
    # Keep the handle: without it ExitCode is empty after the process ends.
    $null = $p.Handle
    if (-not $p.WaitForExit(480000)) {
        Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
        $code = 'timeout'
    } else {
        $code = $p.ExitCode
    }
    Set-Content -Path (Join-Path $dir 'exit') -Value $code
    $pass = 0; $fail = 0
    foreach ($line in (Get-Content (Join-Path $dir 'run.jsonl') -ErrorAction SilentlyContinue)) {
        if ($line -notmatch '"event":"check"') { continue }
        $check = $line | ConvertFrom-Json
        if ($check.pass) { $pass++; Write-Host "PASS $($check.name)" } else { $fail++; Write-Host "FAIL $($check.name)" }
    }
    Write-Host "-- ${run}: exit $code"
    if ("$code" -ne '0') {
        $failed++
        Get-Content (Join-Path $dir 'stderr.txt') -Tail 15 -ErrorAction SilentlyContinue | Write-Host
    }
    $rows += "| $run | $code | $pass | $fail |"
    # WebView2's processes of the run before must be gone before the next one is measured.
    Start-Sleep -Seconds 2
}
Write-Host ''
Write-Host '| run | exit | checks passed | failed |'
Write-Host '|---|---|---|---|'
$rows | ForEach-Object { Write-Host $_ }
if ($failed -gt 0) { exit 1 }
