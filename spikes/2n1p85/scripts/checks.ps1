# S9 (2n1p85), T-0.7: the breakaway checks of plan/08-platforms-release-deep.md §3.6, scripted.
#
# Runs OUTSIDE the package, so what it sees is the real profile. For every run it starts the packaged
# s9.exe through its app execution alias ("launch <policy> <transport>"), which starts the hub with the
# desktop-app policy, which runs npm / pip / setx / gh / a probe as children. Then this script looks
# where the writes landed: the real %APPDATA% and HKCU, or the package's private copy (LocalCache).
#
#   policy     enable = PROCESS_CREATION_DESKTOP_APP_BREAKAWAY_ENABLE_PROCESS_TREE on the hub
#              none   = no attribute                       override, disable = the other two flags
#   transport  direct = hub -> cmd.exe                    conpty = hub -> "s9 term" -> ConPTY -> cmd.exe
#              attr-inside = hub -> cmd.exe created with OVERRIDE|DISABLE_PROCESS_TREE: the control that
#              keeps the command inside the package (attr-disable, attr-override: one flag each)
#
# Every run also starts probes: the package's own exe ("pkg"), a copy of it outside the package
# ("out", and "cmdout" through cmd.exe), and that copy created with each policy ("out-<policy>").
# A probe says whether it has package identity and writes a file under %APPDATA% and a value under HKCU.
#
# It judges nothing by exit code: it writes results.json and summary.md, and fails only if the
# harness itself breaks. Windows PowerShell 5.1.
param(
  [Parameter(Mandatory)] [string] $Out,
  [string] $UpdateMsix,
  [string] $WackReport,
  [Parameter(Mandatory)] [string] $OutsideExe,
  [string] $PackageName = 'Faustian.Preview.Local',
  [string] $Arch = $env:PROCESSOR_ARCHITECTURE
)
$ErrorActionPreference = 'Stop'

$pkg = Get-AppxPackage -Name $PackageName
if (-not $pkg) { throw "checks: the package $PackageName is not installed" }
$pfn = $pkg.PackageFamilyName
$installDir = $pkg.InstallLocation
$alias = Join-Path $env:LOCALAPPDATA 'Microsoft\WindowsApps\faustian-s9.exe'
foreach ($i in 1..30) { if (Test-Path $alias) { break }; Start-Sleep -Seconds 1 }
if (-not (Test-Path $alias)) { throw "checks: the alias is not there: $alias" }
$privateRoaming = Join-Path $env:LOCALAPPDATA "Packages\$pfn\LocalCache\Roaming"
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path $Out).Path
Copy-Item $OutsideExe (Join-Path $Out 's9-outside.exe') -Force
$probes = @('launch', 'hub')
foreach ($p in 'pkg', 'out', 'cmdout', 'out-enable', 'out-disable', 'out-override', 'out-inside') { $probes += $p; $probes += "grand-$p" }

# What one probe did: identity, and where its file and registry writes landed.
function Get-Probe([string] $dir, [string] $tag, [string] $w) {
  $id = Read-Json (Join-Path $dir "id-$w.json")
  $file = Where-Landed "S9Probe\$tag-$w.txt"
  [ordered]@{
    ran         = [bool]$id
    package     = if ($id) { $id.package } else { $null }
    exe         = if ($id) { $id.exe } else { $null }
    fileReal    = $file.real
    filePrivate = $file.private
    regReal     = Test-RegValue 'HKCU:\Software\S9Probe' "$tag-$w"
  }
}
# "P" has package identity, "-" has none; file and registry: "R" real profile, "V" virtualized (not in the real one).
function Format-Probe($p) {
  if (-not $p.ran) { return 'did not run' }
  $i = if ($p.package) { 'P' } else { '-' }
  $f = if ($p.fileReal) { 'R' } elseif ($p.filePrivate) { 'V' } else { '?' }
  $r = if ($p.regReal) { 'R' } else { 'V' }
  "$i $f $r"
}

function Remove-Quiet([string] $path) {
  if (Test-Path $path) { Remove-Item -Recurse -Force $path -ErrorAction SilentlyContinue }
}

# Everything a run may have written, in the real profile and in the package's private copy.
# -Fresh also removes the whole npm and Python folders, so the tools must create them (as on a new
# account). MSIX treats writes into a folder that already exists outside the package differently.
function Reset-State([switch] $Fresh) {
  foreach ($root in @($env:APPDATA, $privateRoaming)) {
    if ($Fresh) { Remove-Quiet (Join-Path $root 'npm'); Remove-Quiet (Join-Path $root 'Python') }
    Remove-Quiet (Join-Path $root 'npm\node_modules\cowsay')
    Get-ChildItem (Join-Path $root 'npm') -Filter 'cowsay*' -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
    Get-ChildItem (Join-Path $root 'npm') -Filter 'cowthink*' -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
    Get-ChildItem (Join-Path $root 'Python') -Recurse -Filter 'cowsay*' -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Quiet (Join-Path $root 'S9Probe')
    Remove-Quiet (Join-Path $root 'GitHub CLI\config.yml')
  }
  Remove-Quiet (Join-Path $privateRoaming 'GitHub CLI')
  # gh reads its sign-in from here. The token is not a real one: `gh auth status` only has to name the user.
  $gh = Join-Path $env:APPDATA 'GitHub CLI'
  New-Item -ItemType Directory -Force -Path $gh | Out-Null
  [System.IO.File]::WriteAllText((Join-Path $gh 'hosts.yml'), "github.com:`n    user: s9-marker`n    oauth_token: gho_s9notarealtoken`n    git_protocol: https`n")
  Remove-Quiet 'HKCU:\Software\S9Probe'
}

function Test-RegValue([string] $key, [string] $name) {
  $k = Get-Item -Path $key -ErrorAction SilentlyContinue
  [bool]($k -and ($k.GetValueNames() -contains $name))
}

function Read-Json([string] $path) {
  if (Test-Path $path) { Get-Content -Raw -Encoding UTF8 $path | ConvertFrom-Json } else { $null }
}

function Read-Log([string] $path) {
  if (Test-Path $path) { [string](Get-Content -Raw -Encoding UTF8 $path) } else { '' }
}

function Where-Landed([string] $relative) {
  $real = Test-Path (Join-Path $env:APPDATA $relative)
  $private = Test-Path (Join-Path $privateRoaming $relative)
  [ordered]@{ real = $real; private = $private }
}

function Invoke-Run([string] $policy, [string] $transport, [string] $fresh) {
  $tag = "$policy$transport$fresh"
  $dir = Join-Path $Out $tag
  $existedBefore = [ordered]@{}
  Reset-State -Fresh:($fresh -eq 'fresh')
  foreach ($f in 'npm', 'Python', 'GitHub CLI') { $existedBefore[$f] = Test-Path (Join-Path $env:APPDATA $f) }
  Write-Host "::group::run $policy / $transport"
  $started = Get-Date
  & $alias launch $policy $transport $tag $dir | Out-Host
  $launchExit = $LASTEXITCODE
  $seconds = [int]((Get-Date) - $started).TotalSeconds

  $hub = Read-Json (Join-Path $dir 'hub.json')
  $exits = [ordered]@{}
  if ($hub) { foreach ($c in $hub.checks) { $exits[$c.name] = $c.exit } }

  $who = [ordered]@{}
  foreach ($w in $probes) { $who[$w] = Get-Probe $dir $tag $w }

  $pipReal = [bool](Get-ChildItem (Join-Path $env:APPDATA 'Python') -Recurse -Directory -Filter 'cowsay' -ErrorAction SilentlyContinue)
  $pipPrivate = [bool](Get-ChildItem (Join-Path $privateRoaming 'Python') -Recurse -Directory -Filter 'cowsay' -ErrorAction SilentlyContinue)
  $ghConfig = Read-Log (Join-Path $env:APPDATA 'GitHub CLI\config.yml')
  $ghConfigPrivate = Read-Log (Join-Path $privateRoaming 'GitHub CLI\config.yml')

  $run = [ordered]@{
    policy     = $policy
    transport  = $transport
    fresh      = ($fresh -eq 'fresh')
    existedBefore = $existedBefore
    tag        = $tag
    launchExit = $launchExit
    seconds    = $seconds
    exits      = $exits
    who        = $who
    npm        = Where-Landed 'npm\node_modules\cowsay\package.json'
    pip        = [ordered]@{ real = $pipReal; private = $pipPrivate }
    setx       = [ordered]@{ real = (Test-RegValue 'HKCU:\Environment' ("S9_SETX_" + $tag.ToUpper())) }
    ghRead     = [ordered]@{ sawRealSignIn = [bool]((Read-Log (Join-Path $dir 'gh-read.log')) -match 's9-marker') }
    ghWrite    = [ordered]@{ real = [bool]($ghConfig -match "s9-$tag"); private = [bool]($ghConfigPrivate -match "s9-$tag") }
    echo       = [ordered]@{ sawMarker = [bool]((Read-Log (Join-Path $dir 'echo.log')) -match "S9-ECHO-$tag") }
  }
  Write-Host ($run | ConvertTo-Json -Depth 6)
  Write-Host '::endgroup::'
  # The user's environment must not keep the test variable.
  Remove-ItemProperty -Path 'HKCU:\Environment' -Name ("S9_SETX_" + $tag.ToUpper()) -ErrorAction SilentlyContinue
  $run
}

$runs = @()
$matrix = @(@('enable', 'direct'), @('enable', 'conpty'), @('none', 'direct'), @('none', 'conpty'), @('disable', 'direct'), @('disable', 'conpty'),
  @('override', 'conpty'), @('none', 'attr-inside'), @('none', 'attr-disable'), @('none', 'attr-override'), @('enable', 'attr-inside'),
  @('enable', 'direct', 'fresh'), @('enable', 'conpty', 'fresh'), @('none', 'direct', 'fresh'), @('none', 'attr-inside', 'fresh'), @('disable', 'direct', 'fresh'))
foreach ($r in $matrix) {
  $runs += , (Invoke-Run $r[0] $r[1] $(if ($r.Count -gt 2) { $r[2] } else { '' }))
}
function Get-Run([string] $policy, [string] $transport, [switch] $Fresh) { $runs | Where-Object { $_.policy -eq $policy -and $_.transport -eq $transport -and $_.fresh -eq [bool]$Fresh } }

# A reference from Windows itself: Invoke-CommandInDesktopPackage starts a command "in the package".
# With -PreventBreakaway the command should stay inside; without it, an exe outside the package may leave.
$icdp = [ordered]@{}
$icdpDir = Join-Path $Out 'icdp'
New-Item -ItemType Directory -Force -Path $icdpDir | Out-Null
Reset-State
foreach ($mode in 'icdp', 'icdp-prevent') {
  try {
    $a = @{ PackageFamilyName = $pfn; AppId = 'Faustian'; Command = (Join-Path $Out 's9-outside.exe'); Args = "probe $mode icdp `"$icdpDir`"" }
    if ($mode -eq 'icdp-prevent') { Invoke-CommandInDesktopPackage @a -PreventBreakaway } else { Invoke-CommandInDesktopPackage @a }
    foreach ($i in 1..30) { if (Test-Path (Join-Path $icdpDir "id-grand-$mode.json")) { break }; Start-Sleep -Seconds 1 }
    $icdp[$mode] = Format-Probe (Get-Probe $icdpDir 'icdp' $mode)
    $icdp["grand-$mode"] = Format-Probe (Get-Probe $icdpDir 'icdp' "grand-$mode")
  } catch { $icdp[$mode] = "failed: $(($_.Exception.Message -split "`n")[0])" }
}
Write-Host ($icdp | ConvertTo-Json)

# Check 7: after an update of the package, do the hub's running children keep working?
$update = [ordered]@{ ran = $false }
if ($UpdateMsix) {
  Write-Host '::group::update while children run'
  Reset-State
  $dir = Join-Path $Out 'update'
  New-Item -ItemType Directory -Force -Path $dir | Out-Null
  $beats = 'launch', 'hub', 'pkgimage', 'outimage', 'cmd', 'ptycmd', 'outptycmd'
  function Get-Beats { $c = [ordered]@{}; foreach ($b in $beats) { $f = Join-Path $dir "beat-$b.txt"; $c[$b] = if (Test-Path $f) { @(Get-Content $f).Count } else { 0 } }; $c }
  Start-Process -FilePath $alias -ArgumentList @('launch', 'enable', 'direct', 'update', "`"$dir`"", 'hold') -WindowStyle Hidden
  foreach ($i in 1..40) { $c = Get-Beats; if ($c.cmd -gt 1 -and $c.pkgimage -gt 1 -and $c.hub -gt 1 -and $c.ptycmd -gt 1 -and $c.outptycmd -gt 1 -and $c.outimage -gt 1) { break }; Start-Sleep -Seconds 1 }
  $before = Get-Beats
  $versionBefore = [string](Get-AppxPackage -Name $PackageName).Version
  $plain = try { Add-AppxPackage -Path $UpdateMsix -ErrorAction Stop; 'ok' } catch { ($_.Exception.Message -split "`n")[0] }
  $forced = $null
  if ($plain -ne 'ok') {
    $forced = try { Add-AppxPackage -Path $UpdateMsix -ForceApplicationShutdown -ErrorAction Stop; 'ok' } catch { ($_.Exception.Message -split "`n")[0] }
  }
  Start-Sleep -Seconds 6
  $a = Get-Beats
  Start-Sleep -Seconds 8
  $b = Get-Beats
  $alive = [ordered]@{}
  foreach ($x in $beats) { $alive[$x] = [bool]($b[$x] -gt $a[$x]) }
  $pkgNow = Get-AppxPackage -Name $PackageName
  # Right after a forced update the alias may still be locked for a moment.
  $aliasAfter = $null
  foreach ($i in 1..10) {
    try { $aliasAfter = & $alias version 2>&1; if ($LASTEXITCODE -eq 0) { break } } catch { $aliasAfter = "error: $($_.Exception.Message)" }
    Start-Sleep -Seconds 2
  }
  $update = [ordered]@{
    ran                 = $true
    beatsBeforeUpdate   = $before
    plainUpdate         = $plain
    forcedUpdate        = $forced
    versionBefore       = $versionBefore
    versionAfter        = [string]$pkgNow.Version
    aliveAfterUpdate    = $alive
    lastPkgimageBeat    = [string](Get-Content (Join-Path $dir 'beat-pkgimage.txt') -Tail 1 -ErrorAction SilentlyContinue)
    lastOutimageBeat    = [string](Get-Content (Join-Path $dir 'beat-outimage.txt') -Tail 1 -ErrorAction SilentlyContinue)
    oldInstallDirExists = [bool](Test-Path $installDir)
    aliasAfterUpdate    = [string]$aliasAfter
  }
  Write-Host ($update | ConvertTo-Json -Depth 5)
  Get-CimInstance Win32_Process | Where-Object { $_.Name -eq 's9.exe' -or $_.Name -eq 's9-outside.exe' -or ($_.CommandLine -and $_.CommandLine -match 'beat-\w+\.txt') } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  Write-Host '::endgroup::'
}

$wack = 'not run'
if ($WackReport -and (Test-Path $WackReport)) { [xml]$wackXml = Get-Content $WackReport; $wack = [string]$wackXml.REPORT.OVERALL_RESULT }

# The eight checks. "pass" needs the write in the real profile with ENABLE on the hub, and NOT there in
# the control (none/attr-inside: the same command kept inside the package). A control that also lands
# in the real profile would mean the check proves nothing. "defaultReal": the hub with no flag at all.
# Judged on the "fresh" runs, where npm and Python have to create their folders.
$control = Get-Run 'none' 'attr-inside' -Fresh
function Judge([string] $transport, [scriptblock] $real) {
  $e = & $real (Get-Run 'enable' $transport -Fresh)
  $d = & $real (Get-Run 'none' 'direct' -Fresh)
  $n = & $real $control
  [ordered]@{ enableReal = [bool]$e; defaultReal = [bool]$d; controlReal = [bool]$n; pass = [bool]($e -and -not $n) }
}
$checks = [ordered]@{}
foreach ($t in 'direct', 'conpty') {
  $e = Get-Run 'enable' $t -Fresh
  $checks[$t] = [ordered]@{
    '1 npm i -g -> real %APPDATA%\npm'              = Judge $t { param($r) $r.npm.real }
    '2 pip install --user -> real %APPDATA%\Python' = Judge $t { param($r) $r.pip.real }
    '3 setx -> real HKCU\Environment'               = Judge $t { param($r) $r.setx.real }
    '4a gh auth status reads the real sign-in'      = [ordered]@{ enableReal = $e.ghRead.sawRealSignIn; pass = $e.ghRead.sawRealSignIn }
    '4b gh config set -> real %APPDATA%\GitHub CLI' = Judge $t { param($r) $r.ghWrite.real }
    '5 the shell runs and answers'                  = [ordered]@{ pass = [bool]($e.echo.sawMarker -and $e.exits['echo'] -eq 0) }
    '6 hub starts an exe of the install folder by path' = [ordered]@{ pass = [bool]($e.who.pkg.ran -and $e.who.pkg.exe -like '*\WindowsApps\*' -and $e.who.'grand-pkg'.ran) }
    'probe: an exe outside the package writes the real %APPDATA%' = Judge $t { param($r) $r.who.out.fileReal }
    'probe: an exe outside the package writes the real HKCU'      = Judge $t { param($r) $r.who.out.regReal }
  }
}
$allPass = $true
foreach ($t in $checks.Keys) { foreach ($c in $checks[$t].Keys) { if (-not $checks[$t][$c].pass) { $allPass = $false } } }
$updatePass = [bool]($update.ran -and $update.aliveAfterUpdate.cmd)

# Who ran this: the user, whether the token is an administrator's, and its integrity level.
$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
$integrity = ((whoami /groups) | Select-String 'Mandatory Label\\(\w+) Mandatory Level' | ForEach-Object { $_.Matches[0].Groups[1].Value }) -join ','
$runner = [ordered]@{
  user      = [Security.Principal.WindowsIdentity]::GetCurrent().Name
  admin     = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
  integrity = $integrity
}

$result = [ordered]@{
  runner        = $runner
  arch          = $Arch
  os            = (Get-CimInstance Win32_OperatingSystem | ForEach-Object { "$($_.Caption) $($_.Version)" })
  packageFamily = $pfn
  packageFull   = $pkg.PackageFullName
  checks        = $checks
  icdp          = $icdp
  update        = $update
  check7pass    = $updatePass
  wack          = $wack
  checks1to6pass = $allPass
  runs          = $runs
}
[System.IO.File]::WriteAllText((Join-Path $Out 'results.json'), ($result | ConvertTo-Json -Depth 8))

$md = @("## S9 breakaway checks: $Arch", '', "- OS: $($result.os)", "- Package: ``$($pkg.PackageFullName)``", "- WACK: $wack", "- Ran as: $($runner.user), administrator: $($runner.admin), integrity: $($runner.integrity)", '')
$md += 'Fresh runs (npm and Python folders removed first; gh keeps its folder, which holds the sign-in):'
$md += ''
$md += '| transport | check | ENABLE on the hub: real | no flag (direct): real | control (kept inside): real | pass |'
$md += '|---|---|---|---|---|---|'
foreach ($t in $checks.Keys) { foreach ($c in $checks[$t].Keys) { $v = $checks[$t][$c]; $md += "| $t | $c | $($v.enableReal) | $($v.defaultReal) | $($v.controlReal) | $($v.pass) |" } }
$md += ''
$md += 'Tool writes per run (real/private):'
$md += ''
$md += '| run (hub policy/transport) | npm, Python folders existed | npm | pip | setx real | gh write | failed exits |'
$md += '|---|---|---|---|---|---|---|'
foreach ($r in $runs) {
  $ex = ($r.exits.Keys | Where-Object { $r.exits[$_] -ne 0 } | ForEach-Object { "$_=$($r.exits[$_])" }) -join ' '
  $md += "| $($r.tag) | $($r.existedBefore.npm), $($r.existedBefore.Python) | $($r.npm.real)/$($r.npm.private) | $($r.pip.real)/$($r.pip.private) | $($r.setx.real) | $($r.ghWrite.real)/$($r.ghWrite.private) | $ex |"
}
$md += ''
$md += 'Probes: `P` has package identity, `-` none; then the file write and the HKCU write: `R` real profile, `V` virtualized.'
$md += ''
$md += '| probe | ' + (($runs | ForEach-Object { $_.tag }) -join ' | ') + ' |'
$md += '|---|' + ('---|' * $runs.Count)
foreach ($w in $probes) { $md += "| $w | " + (($runs | ForEach-Object { Format-Probe $_.who[$w] }) -join ' | ') + ' |' }
$md += ''
$md += 'Invoke-CommandInDesktopPackage with the exe outside the package: ' + (($icdp.Keys | ForEach-Object { "$_ = ``$($icdp[$_])``" }) -join ', ')
$md += ''
$md += "Check 7 (update while children run): pass=$updatePass"
$md += ''
$md += '```json'
$md += ($update | ConvertTo-Json -Depth 5)
$md += '```'
[System.IO.File]::WriteAllLines((Join-Path $Out 'summary.md'), $md)
if ($env:GITHUB_STEP_SUMMARY) { $md | Out-File -Append -Encoding utf8 $env:GITHUB_STEP_SUMMARY }
$md | Write-Host
