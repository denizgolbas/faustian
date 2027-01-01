# UI-1.28 (vzc23z), Windows: the app's GPUI skeleton (examples/skeleton_probe.rs) read through
# UI Automation, the API Narrator and NVDA read: the top bar's toolbar, the gear's button, the
# status line and the hub failure band, each by its AutomationId with its control type and
# name, and the live setting of the two lines (UIA_LiveSettingPropertyId).
# usage (Windows PowerShell 5.1): powershell -File probe-windows.ps1 <exe> <out-dir> [live|band]
# The script is ASCII on purpose (PowerShell 5.1 reads BOM-less files as ANSI): Turkish letters
# are built from code points. Writes <out-dir>\probe.jsonl; exits 1 when a check fails.
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Out, [string]$Break = '')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$AE = [System.Windows.Automation.AutomationElement]
$TS = [System.Windows.Automation.TreeScope]

New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$Exe = (Resolve-Path $Exe).Path
$log = Join-Path $Out 'probe.jsonl'
Set-Content -Path $log -Value '' -NoNewline
$utf8 = New-Object System.Text.UTF8Encoding($false)
$failed = 0
function Emit($obj) { [IO.File]::AppendAllText($log, ($obj | ConvertTo-Json -Compress) + "`n", $utf8) }
function Check($name, [bool]$ok, $detail) {
  if (-not $ok) { $script:failed++ }
  Emit ([ordered]@{ event = 'check'; os = 'windows'; name = $name; ok = $ok; detail = "$detail" })
  Write-Host ("{0,-34} {1}  {2}" -f $name, $(if ($ok) { 'ok' } else { 'FAIL' }), $detail)
}
function S([int[]]$cps) { -join ($cps | ForEach-Object { [char]$_ }) }
$Us = S 0xDC; $c = S 0xE7; $s = S 0x15F; $i = S 0x131; $o = S 0xD6; $g = S 0x11F
# examples/skeleton_probe.rs: LINE and STATUS, before and after each change.
$line = @("Hub'a ula${s}${i}lamad${i}.", "Hub'a yine ula${s}${i}lamad${i}.")
$status = @("Ba${g}lan${i}yor", "Ba${g}l${i} de${g}il")
$expected = @(
  @('app.toolbar.top', 'ControlType.ToolBar', @("${Us}st ${c}ubuk")),
  @('app.label.title', 'ControlType.Text', @("${o}deme")),
  @('app.label.status', 'ControlType.Text', $status),
  @('app.button.settings', 'ControlType.Button', @('Ayarlar')),
  @('app.label.hub-failure', 'ControlType.Text', $line)
)
# UIA's LiveSetting (UIAutomationCore.h): 1 polite, 2 assertive.
$live = @(@('app.label.hub-failure', 2), @('app.label.status', 1))

$appArgs = @('--exit-after-ms', '60000', '--dump-tree', (Join-Path $Out 'gpui-tree.json'))
if ($Break) { $appArgs += @('--break', $Break) }
$p = Start-Process -FilePath $Exe -PassThru -ArgumentList $appArgs `
  -RedirectStandardOutput (Join-Path $Out 'app.jsonl') -RedirectStandardError (Join-Path $Out 'app-stderr.txt')
try {
  for ($k = 0; $k -lt 150 -and $p.MainWindowHandle -eq 0; $k++) { Start-Sleep -Milliseconds 200; $p.Refresh() }
  if ($p.MainWindowHandle -eq 0) { throw 'no main window' }
  $win = $AE::FromHandle($p.MainWindowHandle)
  Emit ([ordered]@{ event = 'window'; name = $win.Current.Name; pid = $p.Id })
  # The first UIA request activates AccessKit; the tree comes with the next frame.
  $all = $null
  for ($k = 0; $k -lt 50; $k++) {
    $all = $win.FindAll($TS::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    if (@($all | Where-Object { $_.Current.AutomationId -eq 'app.toolbar.top' }).Count -gt 0) { break }
    Start-Sleep -Milliseconds 200
  }
  $byId = @{}
  foreach ($e in $all) {
    $id = $e.Current.AutomationId
    Emit ([ordered]@{ event = 'node'; id = $id; type = $e.Current.ControlType.ProgrammaticName; name = $e.Current.Name })
    if ($id) { $byId[$id] = $e }
  }
  foreach ($x in $expected) {
    $e = $byId[$x[0]]
    if ($null -eq $e) { Check "node $($x[0])" $false 'not in the tree'; continue }
    $type = $e.Current.ControlType.ProgrammaticName; $name = $e.Current.Name
    Check "node $($x[0])" (($type -eq $x[1]) -and ($x[2] -contains $name)) "($type, $name) want ($($x[1]), one of $($x[2] -join ' | '))"
  }
  # UIA_LiveSettingPropertyId (30135): .NET's managed client does not support it (its
  # GetCurrentPropertyValue answers "Unsupported Property"), so the probe's own binary reads it
  # in a second process with the COM client, as NVDA does (`--uia-live HWND`).
  # Its stderr stays on the console: 2>&1 would make each line an error under 'Stop' (5.1).
  $uia = @(& $Exe --uia-live ([int64]$p.MainWindowHandle))
  $read = $LASTEXITCODE
  [IO.File]::WriteAllLines((Join-Path $Out 'uia-live.jsonl'), [string[]]$uia, $utf8)
  $liveOf = @{}
  foreach ($l in $uia) {
    try { $j = "$l" | ConvertFrom-Json } catch { continue }
    if ($j.event -eq 'uia_live') { $liveOf[$j.id] = $j.live }
  }
  Check 'live setting readable' ($read -eq 0) "--uia-live exit $read"
  foreach ($x in $live) {
    if (-not $liveOf.ContainsKey($x[0])) { Check "live $($x[0])" $false 'not in the tree'; continue }
    $v = $liveOf[$x[0]]
    Check "live $($x[0])" ($v -eq $x[1]) "LiveSetting $v want $($x[1])"
  }
} finally {
  if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
}
Emit ([ordered]@{ event = 'summary'; failed = $failed })
if ($failed -gt 0) { exit 1 }
exit 0
