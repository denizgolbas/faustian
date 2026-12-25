# The DNS check of the island origin on Windows: WebView2 must not look any island name up.
#
# An island is served at https://faustian-island.<kind>.localhost/ (s1-bridge, plan/13). A
# host name that is looked up in DNS can be answered by somebody else; `.localhost` is the
# one ending the engine resolves by itself. This script runs the app under two independent
# witnesses of DNS traffic and goes red when a name whose first label is `faustian-island`
# shows up in either:
#   - pktmon: every packet on port 53 (Chromium's own resolver and the system's alike);
#   - the DNS Client event log: every name asked of the system resolver.
# Names are read out of the capture (converted to pcapng) in DNS wire format (length-prefixed
# labels).
#
# Four passes:
#   strict   the origin scenario's probe pages (chat, shell, chat) with the island CSP;
#   open     the same pages with connect-src open: each tries a WebSocket to its own host,
#            the one request the scheme handler cannot answer;
#   planted  the fault on purpose: as open, and the page also asks for a name that begins
#            like an island's (faustian-island.s3-planted.example.com). This pass must SEE
#            an island name; if it does not, the check could never go red and the script
#            fails;
#   pages    the render scenario: v2's real chat and shell pages on their origins.
#
# The detector is checked in every pass as well: a name looked up by the system (os control)
# must be seen, and where the page may use the network (open, planted) the name the page
# fetches (engine control) must be seen. Without those, "not seen" would mean nothing.
#
#   origin-dns.ps1 -Exe ...\faustian-s3-chats.exe -Media ... -Strings ... -Out out-origin
# CI only: it changes the system's packet monitor and event log settings.
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Media,
    [Parameter(Mandatory)][string]$Strings,
    [Parameter(Mandatory)][string]$Out
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') {
    Write-Error 'refusing to run outside GitHub Actions: this changes pktmon and event log settings'
    exit 2
}
$Exe = (Resolve-Path $Exe).Path
$Media = (Resolve-Path $Media).Path
$Strings = (Resolve-Path $Strings).Path
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path

$Log = 'Microsoft-Windows-DNS-Client/Operational'
$EngineControl = 's3-origin-control.example.com'
$OsControl = 's3-origin-os-control.example.com'
$Planted = 'faustian-island.s3-planted.example.com'
# The rule: any name that begins with this label is an island's host name.
$IslandLabel = 'faustian-island'
$Passes = @('strict', 'open', 'planted', 'pages')

# DNS names in a binary file whose first label is one of $Firsts.
function Find-Names([string]$File, [string[]]$Firsts) {
    $found = New-Object 'System.Collections.Generic.HashSet[string]'
    if (-not (Test-Path $File)) { return @() }
    $bytes = [System.IO.File]::ReadAllBytes($File)
    $text = [System.Text.Encoding]::GetEncoding(28591).GetString($bytes)
    foreach ($first in $Firsts) {
        $at = 0
        while ($true) {
            $at = $text.IndexOf($first, $at, [System.StringComparison]::OrdinalIgnoreCase)
            if ($at -lt 0) { break }
            $p = $at - 1
            if ($p -ge 0 -and $bytes[$p] -eq $first.Length) {
                $labels = @()
                while ($p -lt $bytes.Length) {
                    $len = [int]$bytes[$p]
                    if ($len -eq 0 -or $len -gt 63 -or ($p + 1 + $len) -gt $bytes.Length) { break }
                    $labels += $text.Substring($p + 1, $len)
                    $p += 1 + $len
                }
                if ($p -lt $bytes.Length -and $bytes[$p] -eq 0 -and $labels.Count -ge 2) {
                    [void]$found.Add(($labels -join '.').ToLowerInvariant())
                }
            }
            $at += $first.Length
        }
    }
    return @($found | Sort-Object)
}

$summary = [ordered]@{}
$problems = @()
foreach ($mode in $Passes) {
    $dir = Join-Path $Out $mode
    New-Item -ItemType Directory -Force $dir | Out-Null
    $etl = Join-Path $dir 'dns.etl'

    & ipconfig /flushdns | Out-Null
    & wevtutil sl $Log /e:false /q:true 2>$null
    & wevtutil cl $Log 2>$null
    & wevtutil sl $Log /e:true /q:true
    & pktmon stop 2>$null | Out-Null
    & pktmon filter remove | Out-Null
    & pktmon filter add s3dns -p 53 | Out-Null
    & pktmon start --capture --pkt-size 0 --file-name $etl | Out-File (Join-Path $dir 'pktmon-start.txt')
    $pktmonStarted = ($LASTEXITCODE -eq 0)

    # The system resolver asks for a name nobody answers: both witnesses must see it.
    Resolve-DnsName -Name $OsControl -Type A -DnsOnly -ErrorAction SilentlyContinue | Out-Null

    if ($mode -eq 'pages') { $scenario = @('--scenario', 'render') } else { $scenario = @('--scenario', 'origin', '--origin-mode', $mode) }
    $runArgs = $scenario + @('--pages', $Media, '--strings', $Strings, '--out', $dir, '--exit-after-ms', '300000')
    $p = Start-Process -FilePath $Exe -ArgumentList $runArgs -PassThru -NoNewWindow `
        -RedirectStandardOutput (Join-Path $dir 'run.jsonl') -RedirectStandardError (Join-Path $dir 'stderr.txt')
    $null = $p.Handle
    if (-not $p.WaitForExit(360000)) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; $code = 'timeout' } else { $code = $p.ExitCode }
    # As in the run this check was first proven with: the DNS Client log is written a moment
    # after the lookup.
    Start-Sleep -Seconds 2

    & pktmon stop | Out-File (Join-Path $dir 'pktmon-stop.txt')
    & pktmon filter remove | Out-Null
    & pktmon etl2pcap $etl --out (Join-Path $dir 'dns.pcapng') 2>&1 | Out-File (Join-Path $dir 'pktmon-pcap.txt')
    & wevtutil sl $Log /e:false /q:true 2>$null

    # The .etl holds the packets compressed; the names are read from the pcapng made of it.
    $pcap = Join-Path $dir 'dns.pcapng'
    $firsts = @($IslandLabel, 's3-origin-control', 's3-origin-os-control')
    $wire = @(Find-Names $pcap $firsts)
    $logged = @()
    try {
        $events = Get-WinEvent -LogName $Log -Oldest -ErrorAction Stop
        $logged = @($events | ForEach-Object { $_.Message } |
            Select-String -Pattern '[A-Za-z0-9.-]*(faustian-island|s3-origin)[A-Za-z0-9.-]*' -AllMatches |
            ForEach-Object { $_.Matches } | ForEach-Object { $_.Value.ToLowerInvariant().TrimEnd('.') } | Sort-Object -Unique)
    } catch {
        $logged = @()
    }
    $logged = @($logged)
    # @() on both sides: a single name is a string, and string + array would be one string.
    $seen = @(@($wire) + @($logged) | Sort-Object -Unique)
    $islandNames = @($seen | Where-Object { $_ -like "$IslandLabel.*" })
    # The planted name is the only island-like name the planted pass may show.
    $unexpected = @($islandNames | Where-Object { $_ -ne $Planted })

    $report = $null
    $reportPath = Join-Path $dir 'report.json'
    if (Test-Path $reportPath) { $report = Get-Content $reportPath -Raw | ConvertFrom-Json }
    $rows = @()
    $cookies = $null
    if ($report -and $mode -ne 'pages') {
        $cookies = $report.data.cookies
        foreach ($island in @($report.data.islands)) {
            $rows += [ordered]@{
                kind       = $island.kind
                origin     = $island.expected_origin
                works      = $island.works
                hello_ms   = $island.hello_ms
                own_socket = $island.page.own_socket
                planted    = $island.page.planted
                csp        = $island.page.csp
            }
        }
    }
    $summary[$mode] = [ordered]@{
        exit                   = $code
        report_pass            = if ($report) { $report.pass } else { $null }
        origins                = if ($report) { $report.origins } else { $null }
        pktmon_started         = $pktmonStarted
        pcap_bytes             = if (Test-Path $pcap) { (Get-Item $pcap).Length } else { 0 }
        names_in_packets       = @($wire)
        names_in_dns_log       = @($logged)
        os_control_seen        = ($seen -contains $OsControl)
        os_control_in_packets  = ($wire -contains $OsControl)
        engine_control_seen    = ($seen -contains $EngineControl)
        island_names_looked_up = @($islandNames)
        planted_seen           = ($seen -contains $Planted)
        islands                = $rows
        cookies                = $cookies
    }

    if ("$code" -ne '0') { $problems += "${mode}: the app exited $code" }
    if (-not ($seen -contains $OsControl)) { $problems += "${mode}: the system's control lookup was not seen, so the detector is blind" }
    if ($mode -in @('open', 'planted') -and -not ($seen -contains $EngineControl)) { $problems += "${mode}: the page's control lookup was not seen, so the detector cannot see the engine's lookups" }
    if ($unexpected.Count -gt 0) { $problems += "${mode}: an island name was looked up in DNS: $($unexpected -join ', ')" }
    if ($mode -eq 'planted' -and -not ($seen -contains $Planted)) { $problems += "planted: the island-like name asked for on purpose was not seen, so this check could not go red" }
    if ($mode -ne 'planted' -and ($seen -contains $Planted)) { $problems += "${mode}: the planted name was seen outside the planted pass" }
}

$summary['island_label'] = $IslandLabel
$summary['planted_name'] = $Planted
$summary['problems'] = $problems
$summary | ConvertTo-Json -Depth 10 | Set-Content (Join-Path $Out 'origin-dns.json')

Write-Host '| pass | island names looked up | controls seen (os / engine) | planted name seen | app exit |'
Write-Host '|---|---|---|---|---|'
foreach ($mode in $Passes) {
    $m = $summary[$mode]
    $names = if ($m.island_names_looked_up.Count -gt 0) { $m.island_names_looked_up -join ', ' } else { 'none' }
    Write-Host "| $mode | $names | $($m.os_control_seen) / $($m.engine_control_seen) | $($m.planted_seen) | $($m.exit) |"
}
Write-Host ''
Write-Host '| pass | island | origin | page works | own WebSocket |'
Write-Host '|---|---|---|---|---|'
foreach ($mode in $Passes) {
    foreach ($row in $summary[$mode].islands) {
        $socket = if ($row.own_socket) { "$($row.own_socket.outcome) after $($row.own_socket.ms) ms" } else { '-' }
        Write-Host "| $mode | $($row.kind) | $($row.origin) | $($row.works) | $socket |"
    }
}
if ($problems.Count -gt 0) {
    $problems | ForEach-Object { Write-Host "PROBLEM $_" }
    exit 1
}
Write-Host 'origin DNS check OK'
