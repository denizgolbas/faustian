# CLI-0.4 (nf7db4): packs faustian.exe into an MSIX with the alias manifest and signs it with a throwaway
# certificate that is trusted on this machine only (as spikes/2n1p85/scripts/pack.ps1 does).
#   pack.ps1 -Exe <faustian.exe> -Arch x64|arm64 -Version 0.0.1.0 -Out <dir> -Pfx <file> -PfxPassword <pw>
param(
  [Parameter(Mandatory)] [string] $Exe,
  [Parameter(Mandatory)] [ValidateSet('x64', 'arm64')] [string] $Arch,
  [Parameter(Mandatory)] [string] $Version,
  [Parameter(Mandatory)] [string] $Out,
  [string] $Pfx,
  [string] $PfxPassword
)
$ErrorActionPreference = 'Stop'
function Find-SdkTool([string] $exe) {
  $all = Get-ChildItem -Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Recurse -Filter $exe -ErrorAction SilentlyContinue
  $tool = $all | Where-Object { $_.FullName -match '\\x64\\' } | Sort-Object FullName -Descending | Select-Object -First 1
  if (-not $tool) { $tool = $all | Sort-Object FullName -Descending | Select-Object -First 1 }
  if (-not $tool) { throw "pack: $exe is not in the Windows SDK on this machine" }
  $tool.FullName
}
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$stage = Join-Path $Out "stage-$Version"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force -Path (Join-Path $stage 'Assets') | Out-Null
Copy-Item $Exe (Join-Path $stage 'faustian.exe')
Add-Type -AssemblyName System.Drawing
foreach ($logo in @(@('StoreLogo.png', 50), @('Square44x44Logo.png', 44), @('Square150x150Logo.png', 150))) {
  $bmp = New-Object System.Drawing.Bitmap($logo[1], $logo[1])
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.Clear([System.Drawing.Color]::FromArgb(255, 40, 60, 110))
  $g.Dispose()
  $bmp.Save((Join-Path $stage "Assets\$($logo[0])"), [System.Drawing.Imaging.ImageFormat]::Png)
  $bmp.Dispose()
}
$manifest = (Get-Content -Raw (Join-Path $PSScriptRoot 'AppxManifest.xml')).Replace('@VERSION@', $Version).Replace('@ARCH@', $Arch)
[System.IO.File]::WriteAllText((Join-Path $stage 'AppxManifest.xml'), $manifest, (New-Object System.Text.UTF8Encoding($false)))
$package = Join-Path $Out "FaustianCliSpike-$Version-$Arch.msix"
$log = Join-Path $Out "makeappx-$Version.log"
& (Find-SdkTool 'makeappx.exe') pack /d $stage /p $package /o | Out-File -Encoding utf8 $log
if ($LASTEXITCODE -ne 0) { Get-Content $log -Tail 40 | Write-Host; throw 'pack: MakeAppx failed' }
if ($Pfx) {
  & (Find-SdkTool 'signtool.exe') sign /fd SHA256 /f $Pfx /p $PfxPassword $package
  if ($LASTEXITCODE -ne 0) { throw 'pack: signing failed' }
}
Write-Host "pack: $package"
