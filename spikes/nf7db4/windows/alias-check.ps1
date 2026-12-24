# CLI-0.4: the MSIX app execution alias starts the Rust exe; the exe reaches an outside hub's pipe from
# inside the package (pipe-server owner check included); and what happens to a child it starts (the way
# `faustian daemon start` will start the hub): broken away from the package, or not.
#   alias-check.ps1 -Repo <repo root> -V2 <v2 extension dir> -Out <dir> -Version <expected --version>
param(
  [Parameter(Mandatory)] [string] $Repo,
  [Parameter(Mandatory)] [string] $V2,
  [Parameter(Mandatory)] [string] $Out,
  [string] $Version = '0.1.79'
)
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$results = New-Object System.Collections.ArrayList
function Record([string] $name, [bool] $ok, [string] $detail) {
  [void]$results.Add([pscustomobject]@{ check = $name; ok = $ok; detail = $detail })
  Write-Host ("{0,-5} {1}  {2}" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $name, $detail)
}
$alias = Join-Path $env:LOCALAPPDATA 'Microsoft\WindowsApps\faustian.exe'
$pkg = Get-AppxPackage -Name 'Faustian.CliSpike.Local'
Record 'the package is installed' ($null -ne $pkg) "$($pkg.PackageFullName)"
Record 'the alias file exists in WindowsApps' (Test-Path $alias) $alias

$v = & $alias --version
Record 'CLI-0.4 the alias starts the Rust exe: faustian --version' ($LASTEXITCODE -eq 0 -and "$v".Trim() -eq $Version) "exit $LASTEXITCODE, printed '$("$v".Trim())'"
$vj = & $alias --version --json
Record 'the alias passes arguments and stdout through (--version --json)' ("$vj".Trim() -eq "{`"v`":1,`"version`":`"$Version`"}") "$vj"

# The process behind the alias has the package identity
$probe = Join-Path $Out 'probe'
New-Item -ItemType Directory -Force $probe | Out-Null
$o = & $alias __spawn-probe $probe (Get-Command node).Source
Write-Host $o
$parent = Get-Content (Join-Path $probe 'parent.txt') -Raw
Record 'the exe started through the alias has a package identity' ($parent -match 'package=Faustian\.CliSpike\.Local') ($parent -replace '\r?\n', ' ')

# The pipe of a hub that runs OUTSIDE the package, from inside it
$node = (Get-Command node).Source
$h = 'C:\nf7h\m'
Remove-Item -Recurse -Force $h -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $h | Out-Null
$hubLog = Join-Path $Out 'hub.out.txt'
$hub = Start-Process -FilePath $node -ArgumentList @("$Repo\spikes\nf7db4\harness\serve.js", '--home', $h, '--hub', 'node', '--v2', $V2) -RedirectStandardOutput $hubLog -RedirectStandardError (Join-Path $Out 'hub.err.txt') -PassThru -WindowStyle Hidden
for ($i = 0; $i -lt 100; $i++) { if ((Test-Path $hubLog) -and ((Get-Content $hubLog -Raw) -match 'READY')) { break }; Start-Sleep -Milliseconds 200 }
$env:USERPROFILE = $h
$s = & $alias status --json
$sc = $LASTEXITCODE
$c = & $alias chats --json
$cc = $LASTEXITCODE
Remove-Item Env:\USERPROFILE
Record 'CLI-0.4 from inside the package: status --json on the outside hub pipe, owner check passes' ($sc -eq 0 -and "$s" -match '"running":true') "exit $sc, $("$s".Substring(0, [Math]::Min(120, "$s".Length)))"
Record 'from inside the package: chats --json (Turkish nicknames survive the pipe)' ($cc -eq 0 -and "$c" -match 'Deli Recep') "exit $cc"
Stop-Process -Id $hub.Id -Force -ErrorAction SilentlyContinue
Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -match 'remote\\hub.js' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }

# Children: did they break away? A package exe's child keeps the package identity whatever the flag
# (2n1p85 finding 1); an exe from outside the package (node: what the hub is) is outside by default.
$real = Join-Path $env:APPDATA 'NF7Probe'
$virt = Join-Path $env:LOCALAPPDATA "Packages\$($pkg.PackageFamilyName)\LocalCache\Roaming\NF7Probe"
Write-Host "outside view of the real folder: $(if (Test-Path $real) { (Get-ChildItem $real).Name -join ', ' } else { 'absent' }); package-private copy: $(if (Test-Path $virt) { (Get-ChildItem $virt).Name -join ', ' } else { 'absent' })"
$labels = [ordered]@{ plain = 'the package exe itself, started with std::process::Command'; breakaway = 'the package exe itself, started with BREAKAWAY_ENABLE_PROCESS_TREE'; 'node-plain' = 'node.exe (outside the package; what the hub is), started with std::process::Command'; 'node-enable' = 'node.exe, started with BREAKAWAY_ENABLE_PROCESS_TREE' }
foreach ($tag in $labels.Keys) {
  $f = Join-Path $probe "$tag.child.txt"
  $info = if (Test-Path $f) { (Get-Content $f -Raw) -replace '\r?\n', ' ' } else { '' }
  $inReal = Test-Path (Join-Path $real "$tag.txt")
  $inVirt = Test-Path (Join-Path $virt "$tag.txt")
  $hasPkg = $info -match 'package=Faustian\.CliSpike\.Local'
  $verdict = if ($inReal) { 'BROKEN AWAY: the write is visible in the real %APPDATA%' } elseif ($inVirt) { 'NOT broken away: the write was virtualised into the package' } else { 'no write seen' }
  Record "INFO child $($labels[$tag]): $verdict" $true "package identity in child report: $hasPkg; real=$inReal virtual=$inVirt"
}
Remove-Item -Recurse -Force $real -ErrorAction SilentlyContinue
$results | ConvertTo-Json -Depth 4 | Out-File -Encoding utf8 (Join-Path $Out 'alias-results.json')
$md = "| check | result | detail |`n|---|---|---|`n" + (($results | ForEach-Object { "| $($_.check) | $(if ($_.ok) { 'PASS' } else { 'FAIL' }) | $(($_.detail -replace '\|', '/' -replace "`r?`n", ' ')) |" }) -join "`n")
$md | Out-File -Encoding utf8 (Join-Path $Out 'alias-summary.md')
if ($env:GITHUB_STEP_SUMMARY) { $md | Out-File -Append -Encoding utf8 $env:GITHUB_STEP_SUMMARY }
$failed = @($results | Where-Object { -not $_.ok }).Count
Write-Host "alias checks: $($results.Count - $failed) passed, $failed failed"
exit $(if ($failed) { 1 } else { 0 })
