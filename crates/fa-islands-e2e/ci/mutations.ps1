# Self-test of the scene's checks on Windows: one run per deliberate fault (a test-hooks build).
#   mutations.ps1 -Exe target\release\faustian-islands-e2e.exe -Media ... -Strings ... -Out out\faults
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Media,
    [Parameter(Mandatory)][string]$Strings,
    [Parameter(Mandatory)][string]$Out
)
$ErrorActionPreference = 'Continue'
$cases = @(
    @('no-freeze', 'hidden web views ≤ 2'),
    @('cap-ignored', 'shown chat web views ≤ ui.liveIslands'),
    @('budget-blind', 'the budget holds or its breach is reported'),
    @('slow-island', 'no frame over 16 ms from island work'),
    # The UI thread held while a web view is made, as when WebView2 was made on it.
    @('creation-holds', 'no frame over 100 ms while an island was being made')
)
$missed = 0
foreach ($c in $cases) {
    $fault = $c[0]; $words = $c[1]
    $dir = Join-Path $Out $fault
    & (Join-Path $PSScriptRoot 'run-win.ps1') -Exe $Exe -Media $Media -Strings $Strings -Out $dir `
        -Extra @('--mutate', $fault, '--steady-ms', '3000') *> (Join-Path $Out "$fault.txt")
    $code = (Get-Content (Join-Path $dir 'exit') -ErrorAction SilentlyContinue | Select-Object -First 1)
    $red = 0
    foreach ($line in (Get-Content (Join-Path $dir 'run.jsonl') -Encoding utf8 -ErrorAction SilentlyContinue)) {
        if ($line -notmatch '"event":"check"') { continue }
        $check = $line | ConvertFrom-Json
        if (-not $check.pass -and $check.name.Contains($words)) { $red++ }
    }
    $wrote = (Test-Path (Join-Path $dir 'report.json'))
    if ("$code" -eq '1' -and $red -ge 1 -and $wrote) {
        Write-Host "CAUGHT ${fault}: `"$words`" is red ($red check(s)), exit 1"
    } else {
        Write-Host "MISSED ${fault}: exit $code, red checks with `"$words`": $red, report written: $wrote"
        Get-Content (Join-Path $Out "$fault.txt") -Tail 20 -ErrorAction SilentlyContinue | Write-Host
        $missed++
    }
}
if ($missed -gt 0) { exit 1 }
exit 0
