# The origin experiment on Windows: which host names does WebView2 look up?
#
# For each mode (strict: the island CSP; open: connect-src allowed) the app loads one probe
# page per candidate origin (https://faustian-island.chat<suffix>/), and the page tries a
# WebSocket to its own host: the one request the scheme handler cannot answer. Meanwhile two
# independent witnesses record DNS traffic:
#   - pktmon: every packet on port 53 (Chromium's own resolver and the system's alike);
#   - the DNS Client event log: every name asked of the system resolver.
# Names are read out of the capture (converted to pcapng) in DNS wire format (length-prefixed
# labels).
#
# The detector is itself checked: a name looked up by the system (os control) must be seen,
# and in "open" mode the name the page fetches (engine control) must be seen. Without those
# two, "not seen" would mean nothing and the script fails.
#
#   origin-dns.ps1 -Exe ...\faustian-s3-chats.exe -Media ... -Strings ... -Out out-origin
# CI only: it changes the system's packet monitor and event log settings.
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Media,
    [Parameter(Mandatory)][string]$Strings,
    [Parameter(Mandatory)][string]$Out,
    [string]$Chosen = '.localhost'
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
$Suffixes = @('', '.localhost', '.invalid', '.test', '.example')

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
foreach ($mode in @('strict', 'open')) {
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

    $runArgs = @('--scenario', 'origin', '--origin-mode', $mode, '--pages', $Media, '--strings', $Strings,
        '--out', $dir, '--exit-after-ms', '300000')
    $p = Start-Process -FilePath $Exe -ArgumentList $runArgs -PassThru -NoNewWindow `
        -RedirectStandardOutput (Join-Path $dir 'run.jsonl') -RedirectStandardError (Join-Path $dir 'stderr.txt')
    $null = $p.Handle
    if (-not $p.WaitForExit(360000)) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; $code = 'timeout' } else { $code = $p.ExitCode }
    Start-Sleep -Seconds 2

    & pktmon stop | Out-File (Join-Path $dir 'pktmon-stop.txt')
    & pktmon filter remove | Out-Null
    & pktmon etl2pcap $etl --out (Join-Path $dir 'dns.pcapng') 2>&1 | Out-File (Join-Path $dir 'pktmon-pcap.txt')
    & wevtutil sl $Log /e:false /q:true 2>$null

    # The .etl holds the packets compressed; the names are read from the pcapng made of it.
    $pcap = Join-Path $dir 'dns.pcapng'
    $firsts = @('faustian-island', 's3-origin-control', 's3-origin-os-control')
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

    $report = $null
    $reportPath = Join-Path $dir 'report.json'
    if (Test-Path $reportPath) { $report = Get-Content $reportPath -Raw | ConvertFrom-Json }
    $rows = @()
    foreach ($suffix in $Suffixes) {
        $name = "faustian-island.chat$suffix"
        $page = $null
        if ($report) { $page = $report.data.candidates | Where-Object { $_.suffix -eq $suffix } | Select-Object -First 1 }
        $rows += [ordered]@{
            suffix       = $suffix
            host         = $name
            looked_up    = ($seen -contains $name)
            in_packets   = ($wire -contains $name)
            in_dns_log   = ($logged -contains $name)
            works        = if ($page) { $page.works } else { $null }
            hello_ms     = if ($page) { $page.hello_ms } else { $null }
            own_socket   = if ($page) { $page.page.own_socket } else { $null }
            csp          = if ($page) { $page.page.csp } else { $null }
        }
    }
    $summary[$mode] = [ordered]@{
        exit                 = $code
        pktmon_started       = $pktmonStarted
        pcap_bytes           = if (Test-Path $pcap) { (Get-Item $pcap).Length } else { 0 }
        names_in_packets     = @($wire)
        names_in_dns_log     = @($logged)
        os_control_seen      = ($seen -contains $OsControl)
        os_control_in_packets = ($wire -contains $OsControl)
        engine_control_seen  = ($seen -contains $EngineControl)
        candidates           = $rows
    }

    if ("$code" -ne '0') { $problems += "${mode}: the app exited $code" }
    if (-not ($seen -contains $OsControl)) { $problems += "${mode}: the system's control lookup was not seen, so the detector is blind" }
    if ($mode -eq 'open' -and -not ($seen -contains $EngineControl)) { $problems += 'open: the page''s control lookup was not seen, so the detector cannot see the engine''s lookups' }
    if ($seen -contains "faustian-island.chat$Chosen") { $problems += "${mode}: the chosen origin's host name was looked up" }
}

$summary['chosen'] = $Chosen
$summary['problems'] = $problems
$summary | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $Out 'origin-dns.json')

Write-Host '| mode | host | looked up (packets / DNS log) | page works | own WebSocket |'
Write-Host '|---|---|---|---|---|'
foreach ($mode in @('strict', 'open')) {
    foreach ($row in $summary[$mode].candidates) {
        $socket = if ($row.own_socket) { "$($row.own_socket.outcome) after $($row.own_socket.ms) ms" } else { '-' }
        Write-Host "| $mode | $($row.host) | $($row.looked_up) ($($row.in_packets) / $($row.in_dns_log)) | $($row.works) | $socket |"
    }
    Write-Host "| $mode | controls | os: $($summary[$mode].os_control_seen), engine: $($summary[$mode].engine_control_seen) | | |"
}
if ($problems.Count -gt 0) {
    $problems | ForEach-Object { Write-Host "PROBLEM $_" }
    exit 1
}
Write-Host 'origin experiment OK'
