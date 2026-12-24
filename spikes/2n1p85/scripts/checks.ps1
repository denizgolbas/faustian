# S9 (2n1p85), T-0.7: the breakaway checks of plan/08-platforms-release-deep.md §3.6, scripted.
#
# Runs OUTSIDE the package, so what it sees is the real profile. For every run it starts the packaged
# s9.exe through its app execution alias ("launch <policy> <transport>"), which starts the hub with the
# desktop-app policy, which runs npm / pip / setx / gh / a probe as children. Then this script looks
# where the writes landed: the real %APPDATA% and HKCU, or the package's private copy (LocalCache).
#
#   policy     enable = PROCESS_CREATION_DESKTOP_APP_BREAKAWAY_ENABLE_PROCESS_TREE on the hub
#              none   = no attribute (the control)        override, disable = the other two flags
#   transport  direct = hub -> cmd.exe                    conpty = hub -> "s9 term" -> ConPTY -> cmd.exe
#
# It judges nothing by exit code: it writes results.json and summary.md, and fails only if the
# harness itself breaks. Windows PowerShell 5.1.
param(
  [Parameter(Mandatory)] [string] $Out,
  [string] $UpdateMsix,
  [string] $WackReport,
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

function Remove-Quiet([string] $path) {
  if (Test-Path $path) { Remove-Item -Recurse -Force $path -ErrorAction SilentlyContinue }
}

# Everything a run may have written, in the real profile and in the package's private copy.
function Reset-State {
  foreach ($root in @($env:APPDATA, $privateRoaming)) {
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

function Invoke-Run([string] $policy, [string] $transport) {
  $tag = "$policy$transport"
  $dir = Join-Path $Out $tag
  Reset-State
  Write-Host "::group::run $policy / $transport"
  $started = Get-Date
  & $alias launch $policy $transport $tag $dir | Out-Host
  $launchExit = $LASTEXITCODE
  $seconds = [int]((Get-Date) - $started).TotalSeconds

  $hub = Read-Json (Join-Path $dir 'hub.json')
  $exits = [ordered]@{}
  if ($hub) { foreach ($c in $hub.checks) { $exits[$c.name] = $c.exit } }

  $who = [ordered]@{}
  foreach ($w in 'launch', 'hub', 'child', 'grandchild') {
    $id = Read-Json (Join-Path $dir "id-$w.json")
    $file = Where-Landed "S9Probe\$tag-$w.txt"
    $who[$w] = [ordered]@{
      ran            = [bool]$id
      package        = if ($id) { $id.package } else { $null }
      exeInWindowsApps = [bool]($id -and $id.exe -like '*\WindowsApps\*')
      fileReal       = $file.real
      filePrivate    = $file.private
      regReal        = Test-RegValue 'HKCU:\Software\S9Probe' "$tag-$w"
    }
  }

  $pipReal = [bool](Get-ChildItem (Join-Path $env:APPDATA 'Python') -Recurse -Directory -Filter 'cowsay' -ErrorAction SilentlyContinue)
  $pipPrivate = [bool](Get-ChildItem (Join-Path $privateRoaming 'Python') -Recurse -Directory -Filter 'cowsay' -ErrorAction SilentlyContinue)
  $ghConfig = Read-Log (Join-Path $env:APPDATA 'GitHub CLI\config.yml')
  $ghConfigPrivate = Read-Log (Join-Path $privateRoaming 'GitHub CLI\config.yml')

  $run = [ordered]@{
    policy     = $policy
    transport  = $transport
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
foreach ($r in @(@('enable', 'direct'), @('enable', 'conpty'), @('none', 'direct'), @('none', 'conpty'), @('override', 'conpty'), @('disable', 'conpty'))) {
  $runs += , (Invoke-Run $r[0] $r[1])
}
function Get-Run([string] $policy, [string] $transport) { $runs | Where-Object { $_.policy -eq $policy -and $_.transport -eq $transport } }

# Check 7: after an update of the package, do the hub's running children keep working?
$update = [ordered]@{ ran = $false }
if ($UpdateMsix) {
  Write-Host '::group::update while children run'
  Reset-State
  $dir = Join-Path $Out 'update'
  New-Item -ItemType Directory -Force -Path $dir | Out-Null
  $beats = 'launch', 'hub', 'pkgimage', 'cmd'
  function Get-Beats { $c = [ordered]@{}; foreach ($b in $beats) { $f = Join-Path $dir "beat-$b.txt"; $c[$b] = if (Test-Path $f) { @(Get-Content $f).Count } else { 0 } }; $c }
  Start-Process -FilePath $alias -ArgumentList @('launch', 'enable', 'direct', 'update', "`"$dir`"", 'hold') -WindowStyle Hidden
  foreach ($i in 1..40) { $c = Get-Beats; if ($c.cmd -gt 1 -and $c.pkgimage -gt 1 -and $c.hub -gt 1) { break }; Start-Sleep -Seconds 1 }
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
  $aliasAfter = & $alias version
  $update = [ordered]@{
    ran                 = $true
    beatsBeforeUpdate   = $before
    plainUpdate         = $plain
    forcedUpdate        = $forced
    versionBefore       = $versionBefore
    versionAfter        = [string]$pkgNow.Version
    aliveAfterUpdate    = $alive
    lastPkgimageBeat    = [string](Get-Content (Join-Path $dir 'beat-pkgimage.txt') -Tail 1 -ErrorAction SilentlyContinue)
    oldInstallDirExists = [bool](Test-Path $installDir)
    aliasAfterUpdate    = [string]$aliasAfter
  }
  Write-Host ($update | ConvertTo-Json -Depth 5)
  Get-CimInstance Win32_Process | Where-Object { $_.Name -eq 's9.exe' -or ($_.CommandLine -and $_.CommandLine -match 'beat-cmd\.txt') } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  Write-Host '::endgroup::'
}

$wack = 'not run'
if ($WackReport -and (Test-Path $WackReport)) { [xml]$w = Get-Content $WackReport; $wack = [string]$w.REPORT.OVERALL_RESULT }

# The eight checks. "pass" needs the write in the real profile with ENABLE, and NOT there in the control:
# a control that also lands in the real profile would mean the check proves nothing.
function Judge([string] $transport, [scriptblock] $real) {
  $e = & $real (Get-Run 'enable' $transport)
  $n = & $real (Get-Run 'none' $transport)
  [ordered]@{ enableReal = [bool]$e; controlReal = [bool]$n; pass = [bool]($e -and -not $n) }
}
$checks = [ordered]@{}
foreach ($t in 'direct', 'conpty') {
  $e = Get-Run 'enable' $t
  $checks[$t] = [ordered]@{
    '1 npm i -g -> real %APPDATA%\npm'              = Judge $t { param($r) $r.npm.real }
    '2 pip install --user -> real %APPDATA%\Python' = Judge $t { param($r) $r.pip.real }
    '3 setx -> real HKCU\Environment'               = Judge $t { param($r) $r.setx.real }
    '4a gh auth status reads the real sign-in'      = [ordered]@{ enableReal = $e.ghRead.sawRealSignIn; pass = $e.ghRead.sawRealSignIn }
    '4b gh config set -> real %APPDATA%\GitHub CLI' = Judge $t { param($r) $r.ghWrite.real }
    '5 the shell runs and answers'                  = [ordered]@{ pass = [bool]($e.echo.sawMarker -and $e.exits['echo'] -eq 0) }
    '6 hub starts an exe of the install folder by path' = [ordered]@{ pass = [bool]($e.who.child.ran -and $e.who.child.exeInWindowsApps -and $e.who.grandchild.ran) }
    'probe: own file write -> real %APPDATA%'       = Judge $t { param($r) $r.who.child.fileReal }
    'probe: own HKCU write -> real HKCU'            = Judge $t { param($r) $r.who.child.regReal }
  }
}
$allPass = $true
foreach ($t in $checks.Keys) { foreach ($c in $checks[$t].Keys) { if (-not $checks[$t][$c].pass) { $allPass = $false } } }
$updatePass = [bool]($update.ran -and $update.aliveAfterUpdate.cmd)

$result = [ordered]@{
  arch          = $Arch
  os            = (Get-CimInstance Win32_OperatingSystem | ForEach-Object { "$($_.Caption) $($_.Version)" })
  packageFamily = $pfn
  packageFull   = $pkg.PackageFullName
  checks        = $checks
  update        = $update
  check7pass    = $updatePass
  wack          = $wack
  checks1to6pass = $allPass
  runs          = $runs
}
[System.IO.File]::WriteAllText((Join-Path $Out 'results.json'), ($result | ConvertTo-Json -Depth 8))

$md = @("## S9 breakaway checks: $Arch", '', "- OS: $($result.os)", "- Package: ``$($pkg.PackageFullName)``", "- WACK: $wack", '')
$md += '| transport | check | ENABLE: real profile | control (no flag): real profile | pass |'
$md += '|---|---|---|---|---|'
foreach ($t in $checks.Keys) { foreach ($c in $checks[$t].Keys) { $v = $checks[$t][$c]; $md += "| $t | $c | $($v.enableReal) | $($v.controlReal) | $($v.pass) |" } }
$md += ''
$md += '| run | hub has identity | child has identity | grandchild has identity | child file real/private | npm real/private | pip real/private | setx real | gh write real/private |'
$md += '|---|---|---|---|---|---|---|---|---|'
foreach ($r in $runs) {
  $md += "| $($r.policy)/$($r.transport) | $([bool]$r.who.hub.package) | $([bool]$r.who.child.package) | $([bool]$r.who.grandchild.package) | $($r.who.child.fileReal)/$($r.who.child.filePrivate) | $($r.npm.real)/$($r.npm.private) | $($r.pip.real)/$($r.pip.private) | $($r.setx.real) | $($r.ghWrite.real)/$($r.ghWrite.private) |"
}
$md += ''
$md += "Check 7 (update while children run): pass=$updatePass"
$md += ''
$md += '```json'
$md += ($update | ConvertTo-Json -Depth 5)
$md += '```'
[System.IO.File]::WriteAllLines((Join-Path $Out 'summary.md'), $md)
if ($env:GITHUB_STEP_SUMMARY) { $md | Out-File -Append -Encoding utf8 $env:GITHUB_STEP_SUMMARY }
$md | Write-Host
