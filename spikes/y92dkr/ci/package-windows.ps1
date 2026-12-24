# Windows packages of the hello-world: a zip and an unsigned MSIX (the Store signs the real one).
#   package-windows.ps1 -Arch x64|arm64 -Version 0.0.1 -Bins <dir with the release exes> -Out <dir>
param(
  [Parameter(Mandatory)][ValidateSet('x64', 'arm64')][string]$Arch,
  [Parameter(Mandatory)][string]$Version,
  [Parameter(Mandatory)][string]$Bins,
  [Parameter(Mandatory)][string]$Out
)
$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^(\d+)\.(\d+)\.(\d+)') { throw "the version must start with a.b.c, not $Version" }
$packageVersion = "$($Matches[1]).$($Matches[2]).$($Matches[3]).0"
$identity = if ($env:MSIX_IDENTITY_NAME) { $env:MSIX_IDENTITY_NAME } else { 'Faustian.S8Hello' }
$publisher = if ($env:MSIX_PUBLISHER) { $env:MSIX_PUBLISHER } else { 'CN=Faustian S8 Throwaway' }

# The SDK's tools run on the host: x64 builds also run on arm64 Windows, under emulation.
function Find-SdkTool([string]$exe) {
  $all = Get-ChildItem -Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Recurse -Filter $exe -ErrorAction SilentlyContinue
  $tool = $all | Where-Object { $_.FullName -match '\\x64\\' } | Sort-Object FullName -Descending | Select-Object -First 1
  if (-not $tool) { throw "$exe was not found (the Windows SDK)" }
  return $tool.FullName
}

New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path $Out).Path
# Names never end the way v2's assets do (…-win32-x64.zip): the version comes last.
$name = "s8test-win32-$Arch-$Version"
$work = Join-Path $Out 'stage'
if (Test-Path $work) { Remove-Item -Recurse -Force $work }

# ---- zip
$zipDir = Join-Path $work $name
New-Item -ItemType Directory -Force -Path $zipDir | Out-Null
Copy-Item (Join-Path $Bins 's8-hello.exe'), (Join-Path $Bins 's8-rel.exe') $zipDir
Compress-Archive -Path $zipDir -DestinationPath (Join-Path $Out "$name.zip") -Force

# ---- msix
$stage = Join-Path $work 'msix'
$assets = Join-Path $stage 'Assets'
New-Item -ItemType Directory -Force -Path $assets | Out-Null
Copy-Item (Join-Path $Bins 's8-hello.exe'), (Join-Path $Bins 's8-rel.exe') $stage

Add-Type -AssemblyName System.Drawing
function Save-Logo([string]$file, [int]$w, [int]$h) {
  $bmp = New-Object System.Drawing.Bitmap $w, $h
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = 'AntiAlias'
  $g.Clear([System.Drawing.Color]::FromArgb(255, 30, 31, 36))
  $side = [Math]::Min($w, $h)
  $brush = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 62, 99, 221))
  $g.FillEllipse($brush, [int](($w - $side * 0.6) / 2), [int](($h - $side * 0.6) / 2), [int]($side * 0.6), [int]($side * 0.6))
  $g.Dispose(); $brush.Dispose()
  $bmp.Save((Join-Path $assets $file), [System.Drawing.Imaging.ImageFormat]::Png)
  $bmp.Dispose()
}
Save-Logo 'StoreLogo.png' 50 50
Save-Logo 'Square150x150Logo.png' 150 150
Save-Logo 'Square44x44Logo.png' 44 44
Save-Logo 'Wide310x150Logo.png' 310 150

$xml = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'msix\AppxManifest.xml'))
$esc = { param($s) [Security.SecurityElement]::Escape($s) }
$xml = $xml.Replace('@NAME@', (& $esc $identity)).Replace('@PUBLISHER@', (& $esc $publisher)).Replace('@VERSION@', $packageVersion).Replace('@ARCH@', $Arch)
if ($xml -match '@[A-Z_]+@') { throw "the manifest still holds $($Matches[0])" }
[IO.File]::WriteAllText((Join-Path $stage 'AppxManifest.xml'), $xml, (New-Object System.Text.UTF8Encoding $false))

$makepri = Find-SdkTool 'makepri.exe'
$makeappx = Find-SdkTool 'makeappx.exe'
$pri = Join-Path $work 'pri'
New-Item -ItemType Directory -Force -Path $pri | Out-Null
Copy-Item -Recurse $assets (Join-Path $pri 'Assets')
Copy-Item (Join-Path $stage 'AppxManifest.xml') $pri
& $makepri createconfig /cf (Join-Path $pri 'priconfig.xml') /dq en-US /pv 10.0.0 /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'makepri createconfig failed' }
& $makepri new /pr $pri /cf (Join-Path $pri 'priconfig.xml') /mn (Join-Path $pri 'AppxManifest.xml') /of (Join-Path $stage 'resources.pri') /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'makepri new failed' }

$package = Join-Path $Out "$name.msix"
$log = Join-Path $work 'makeappx.log'
& $makeappx pack /d $stage /p $package /o | Out-File -Encoding utf8 $log
if ($LASTEXITCODE -ne 0) { Get-Content $log -Tail 40 | Write-Host; throw 'MakeAppx failed' }
Remove-Item -Recurse -Force $work
Get-ChildItem $Out | Format-Table Length, Name -AutoSize
