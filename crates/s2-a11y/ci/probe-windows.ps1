# Windows: read the probe window's tree through UI Automation (the API Narrator and NVDA use),
# act on it the way a screen reader does, and read the result back.
# usage (Windows PowerShell 5.1): powershell -File probe-windows.ps1 <exe> <out-dir>
# Writes <out-dir>\probe.jsonl (one JSON object per line); exit code 1 if any check fails.
# The script is ASCII on purpose (PowerShell 5.1 reads BOM-less files as ANSI); Turkish
# letters are built from code points.
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Out)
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
  Write-Host ("{0,-28} {1}  {2}" -f $name, $(if ($ok) { 'ok' } else { 'FAIL' }), $detail)
}
function S([int[]]$cps) { -join ($cps | ForEach-Object { [char]$_ }) }
$typed = 'merhaba ' + (S 0x11F, 0xFC, 0x15F)          # "merhaba ğüş"
$sent = 'G' + (S 0xF6) + 'nderildi: ' + $typed          # "Gönderildi: merhaba ğüş"

$p = Start-Process -FilePath $Exe -PassThru `
  -ArgumentList @('--exit-after-ms', '90000', '--dump-tree', (Join-Path $Out 'gpui-tree.json')) `
  -RedirectStandardOutput (Join-Path $Out 'app.jsonl') -RedirectStandardError (Join-Path $Out 'app-stderr.txt')
try {
  for ($i = 0; $i -lt 150 -and $p.MainWindowHandle -eq 0; $i++) { Start-Sleep -Milliseconds 200; $p.Refresh() }
  if ($p.MainWindowHandle -eq 0) { throw 'no main window' }
  $win = $AE::FromHandle($p.MainWindowHandle)
  Emit ([ordered]@{ event = 'window'; name = $win.Current.Name; class = $win.Current.ClassName; pid = $p.Id })

  function ById($id) {
    $cond = New-Object System.Windows.Automation.PropertyCondition($AE::AutomationIdProperty, $id)
    $win.FindFirst($TS::Descendants, $cond)
  }
  # The first UIA request activates AccessKit; GPUI sends the full tree on its next frame.
  $t0 = Get-Date
  $list = $null
  for ($i = 0; $i -lt 100 -and -not $list; $i++) { $list = ById 'agent-list'; if (-not $list) { Start-Sleep -Milliseconds 100 } }
  Emit ([ordered]@{ event = 'tree_ready'; ms = [int]((Get-Date) - $t0).TotalMilliseconds })

  # Full dump (raw view: everything the provider exposes).
  $walker = [System.Windows.Automation.TreeWalker]::RawViewWalker
  function Walk($el, $depth) {
    $c = $walker.GetFirstChild($el)
    while ($c) {
      $val = $null
      try { $val = $c.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value } catch {}
      Emit ([ordered]@{ event = 'uia_node'; depth = $depth; type = $c.Current.ControlType.ProgrammaticName;
          name = $c.Current.Name; id = $c.Current.AutomationId; value = $val; focusable = $c.Current.IsKeyboardFocusable })
      if ($depth -lt 12) { Walk $c ($depth + 1) }
      $c = $walker.GetNextSibling($c)
    }
  }
  Walk $win 0

  foreach ($want in @(@('agent-list', 'ControlType.List'), @('send', 'ControlType.Button'),
      @('message', 'ControlType.Edit'), @('editor', 'ControlType.Edit'))) {
    $el = ById $want[0]
    $ok = $el -and $el.Current.ControlType.ProgrammaticName -eq $want[1] -and $el.Current.Name
    Check "role_and_name:$($want[0])" $ok $(if ($el) { "$($el.Current.ControlType.ProgrammaticName) '$($el.Current.Name)'" } else { 'missing' })
  }
  $items = 0..2 | ForEach-Object { ById "agent-$_" } | Where-Object { $_ -and $_.Current.ControlType.ProgrammaticName -eq 'ControlType.ListItem' }
  Check 'list_items' (@($items).Count -eq 3) ("{0} items: {1}" -f @($items).Count, ((@($items) | ForEach-Object { $_.Current.Name }) -join ', '))

  # Text field: set the value through ValuePattern (what a reader's "type into field" does).
  $field = ById 'message'
  $field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($typed)
  Start-Sleep -Milliseconds 500
  $v = (ById 'message').GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
  Check 'field_echo' ($v -eq $typed) "value='$v'"

  # Button: Invoke, then read the status label.
  (ById 'send').GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
  Start-Sleep -Milliseconds 500
  $status = (ById 'status').Current.Name
  Check 'button_press' ($status -eq $sent) "status='$status'"

  # Editor: TextPattern. Read the caret's line, move the caret to line 3 col 5, read it again.
  $TP = [System.Windows.Automation.TextPattern]
  $TU = [System.Windows.Automation.Text.TextUnit]
  $ed = ById 'editor'
  $tp = $ed.GetCurrentPattern($TP::Pattern)
  $line0 = $tp.GetSelection()[0].Clone(); $line0.ExpandToEnclosingUnit($TU::Line)
  Emit ([ordered]@{ event = 'caret_line_before'; text = $line0.GetText(-1) })
  $r = $tp.DocumentRange.Clone()
  $r.MoveEndpointByRange([System.Windows.Automation.Text.TextPatternRangeEndpoint]::End, $r,
    [System.Windows.Automation.Text.TextPatternRangeEndpoint]::Start)
  [void]$r.Move($TU::Line, 2); [void]$r.Move($TU::Character, 4)
  $r.Select()
  Start-Sleep -Milliseconds 500
  $tp = (ById 'editor').GetCurrentPattern($TP::Pattern)
  $line = $tp.GetSelection()[0].Clone(); $line.ExpandToEnclosingUnit($TU::Line)
  $text = $line.GetText(-1)
  $caret = (ById 'caret').Current.Name
  Check 'editor_line' ($text -like '*println!*' -and $caret -like 'Sat*r 3, s*tun 5*') "line='$($text.TrimEnd())' caret_label='$caret'"

  # Focus through UIA (SetFocus -> AccessKit Focus action) and read it back.
  # On a runner the window may not hold system focus, so the OS-side focused element is only
  # logged; the check is that the request reached GPUI (its own tree dump names the focus).
  (ById 'agent-1').SetFocus()
  Start-Sleep -Milliseconds 600
  $f = $AE::FocusedElement
  Emit ([ordered]@{ event = 'os_focus'; id = $f.Current.AutomationId; name = $f.Current.Name })
  $j = Get-Content -Raw -Encoding UTF8 (Join-Path $Out 'gpui-tree.json') | ConvertFrom-Json
  $gf = $j.nodes.($j.gpui_focus).aria.label
  Check 'focus_action' ($gf -eq ('Belge yaz' + (S 0x131) + 'm' + (S 0x131))) "gpui_focus='$gf' os_focus='$($f.Current.AutomationId)'"
}
catch {
  $failed++
  Emit ([ordered]@{ event = 'error'; msg = "$_"; at = "$($_.InvocationInfo.PositionMessage)" })
  Write-Host "error: $_"
}
finally {
  if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
}
Write-Host "failed checks: $failed"
exit [int]($failed -gt 0)
