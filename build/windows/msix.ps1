# Makes Faustian's MSIX package for the Microsoft Store from a built folder (build.sh win32-<arch>),
# with the Windows SDK's MakeAppx and MakePri. The package is unsigned: the Store signs what it
# publishes, and CI signs a copy with a throwaway certificate to install it (see windows.yml).
#
# What differs from the zip and the installer, in a copy of the folder (the zip is not touched):
#   - product.json says `faustianStore: microsoft`: the updater and the command install stand down
#     and the alarm and MCP command go through the alias (extension/msstore.js). Its AppUserModelID
#     goes: a packaged app has the package's, which the Start menu, the taskbar and notifications use.
#   - bin\faustian.exe, the console launcher behind the `faustian` alias (launcher.cs), compiled
#     with the C# compiler of the .NET Framework that comes with Windows.
#   - Assets\: the logos the manifest names, drawn from assets/icon-1024.png, and resources.pri.
#   - AppxManifest.xml (msix/AppxManifest.xml filled in).
#
# The identity comes from the environment, as Partner Center gives it (see STORE.md); without it,
# placeholders that are fine for a local or CI build and refused by the Store:
#   MSIX_IDENTITY_NAME            Package/Identity/Name                 (Faustian.Local)
#   MSIX_PUBLISHER                Package/Identity/Publisher, CN=…      (CN=Faustian Local Build)
#   MSIX_PUBLISHER_DISPLAY_NAME   Package/Properties/PublisherDisplayName (Faustian)
#
# Write virtualization (see the manifest and STORE.md):
#   MSIX_VIRTUALIZATION   targeted (or empty): on, except npm's global prefix, pip's install folders,
#                         gh's settings and HKCU\Environment; needs unvirtualizedResources.
#                         full: on everywhere, with no restricted capability besides runFullTrust
#                         (plan B, if the Store refuses the exclusions: what then breaks is in STORE.md).
#
# Usage: msix.ps1 <built folder> <version> <x64|arm64> <out folder> [package version] [file name]
#   The package version is msix-version.js's mapping of <version> unless given (a.b.c.0).
#   The file is Faustian-<version>-win32-<arch>.msix unless named (without .msix).
param([string]$App, [string]$Version, [string]$Arch, [string]$Out, [string]$PackageVersion, [string]$Name)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$App = (Resolve-Path $App).Path
$Version = $Version -replace '^v', ''
if ($Arch -ne 'x64' -and $Arch -ne 'arm64') { throw "msix: the architecture must be x64 or arm64, not $Arch" }
if (-not $PackageVersion) {
  $PackageVersion = (& node (Join-Path $PSScriptRoot 'msix-version.js') $Version)
  if ($LASTEXITCODE -ne 0) { throw "msix: $Version has no package version" }
}
if ($PackageVersion -notmatch '^\d+\.\d+\.\d+\.0$') { throw "msix: the package version must be a.b.c.0, not $PackageVersion" }
if (-not $Name) { $Name = "Faustian-$Version-win32-$Arch" }

$identity = if ($env:MSIX_IDENTITY_NAME) { $env:MSIX_IDENTITY_NAME } else { 'Faustian.Local' }
$publisher = if ($env:MSIX_PUBLISHER) { $env:MSIX_PUBLISHER } else { 'CN=Faustian Local Build' }
$publisherName = if ($env:MSIX_PUBLISHER_DISPLAY_NAME) { $env:MSIX_PUBLISHER_DISPLAY_NAME } else { 'Faustian' }
$virtualization = if ($env:MSIX_VIRTUALIZATION) { $env:MSIX_VIRTUALIZATION } else { 'targeted' }
if ($virtualization -ne 'targeted' -and $virtualization -ne 'full') { throw "msix: MSIX_VIRTUALIZATION must be targeted or full, not $virtualization" }
if (-not $env:MSIX_IDENTITY_NAME -or -not $env:MSIX_PUBLISHER) { Write-Warning 'msix: no Partner Center identity (MSIX_IDENTITY_NAME, MSIX_PUBLISHER): placeholders, fine to test, refused by the Store' }

# ---------------------------------------------------------------- tools

function Find-SdkTool([string]$exe) {
  $tool = Get-ChildItem -Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Recurse -Filter $exe -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match '\\x64\\' } | Sort-Object FullName -Descending | Select-Object -First 1
  if (-not $tool) { throw "msix: $exe was not found (the Windows SDK)" }
  return $tool.FullName
}
$makeappx = Find-SdkTool 'makeappx.exe'
$makepri = Find-SdkTool 'makepri.exe'
$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
if (-not (Test-Path $csc)) { $csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework\v4.0.30319\csc.exe' }
if (-not (Test-Path $csc)) { throw 'msix: csc.exe of the .NET Framework was not found' }

# ---------------------------------------------------------------- the folder

$stage = Join-Path (Split-Path -Parent $App) "msix-$Arch"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
robocopy $App $stage /MIR /NFL /NDL /NJH /NJS /NP | Out-Null
if ($LASTEXITCODE -ge 8) { throw "msix: copying the build failed (robocopy $LASTEXITCODE)" }
$global:LASTEXITCODE = 0

# The Store build's flag, and no AppUserModelID of its own.
& node -e "const fs = require('fs'); const f = process.argv[1]; const p = JSON.parse(fs.readFileSync(f, 'utf8')); p.faustianStore = 'microsoft'; delete p.win32AppUserModelId; fs.writeFileSync(f, JSON.stringify(p, null, 2));" (Join-Path $stage 'resources\app\product.json')
if ($LASTEXITCODE -ne 0) { throw 'msix: product.json could not be changed' }

# The `faustian` alias's launcher, with Faustian's icon.
& $csc /nologo /target:exe /platform:anycpu /optimize+ "/win32icon:$(Join-Path $root 'assets\icon.ico')" "/out:$(Join-Path $stage 'bin\faustian.exe')" (Join-Path $PSScriptRoot 'launcher.cs')
if ($LASTEXITCODE -ne 0) { throw 'msix: the launcher did not compile' }

# ---------------------------------------------------------------- logos

Add-Type -AssemblyName System.Drawing
$assets = Join-Path $stage 'Assets'
New-Item -ItemType Directory -Force -Path $assets | Out-Null
$source = [System.Drawing.Image]::FromFile((Join-Path $root 'assets\icon-1024.png'))
$attributes = New-Object System.Drawing.Imaging.ImageAttributes
$attributes.SetWrapMode([System.Drawing.Drawing2D.WrapMode]::TileFlipXY)

# The icon, `fill` of the shorter side, in the middle of a transparent w x h picture.
function Save-Logo([string]$file, [int]$w, [int]$h, [double]$fill) {
  $bmp = New-Object System.Drawing.Bitmap $w, $h, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.Clear([System.Drawing.Color]::Transparent)
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
  $side = [int][Math]::Round([Math]::Min($w, $h) * $fill)
  $rect = New-Object System.Drawing.Rectangle ([int][Math]::Floor(($w - $side) / 2)), ([int][Math]::Floor(($h - $side) / 2)), $side, $side
  $g.DrawImage($source, $rect, 0, 0, $source.Width, $source.Height, [System.Drawing.GraphicsUnit]::Pixel, $attributes)
  $g.Dispose()
  $bmp.Save((Join-Path $assets $file), [System.Drawing.Imaging.ImageFormat]::Png)
  $bmp.Dispose()
}

$scales = @{ 100 = 1.0; 125 = 1.25; 150 = 1.5; 200 = 2.0; 400 = 4.0 }
$px = { param($n) [int][Math]::Round($n, [MidpointRounding]::AwayFromZero) }
foreach ($s in $scales.Keys) {
  $k = $scales[$s]
  # The Store's own picture of the app, and the Start menu's and taskbar's (the icon has its margin).
  Save-Logo "StoreLogo.scale-$s.png" (& $px (50 * $k)) (& $px (50 * $k)) 1.0
  Save-Logo "Square44x44Logo.scale-$s.png" (& $px (44 * $k)) (& $px (44 * $k)) 1.0
  # Tiles: the icon a little smaller, as tiles show it.
  Save-Logo "Square150x150Logo.scale-$s.png" (& $px (150 * $k)) (& $px (150 * $k)) 0.66
  Save-Logo "Wide310x150Logo.scale-$s.png" (& $px (310 * $k)) (& $px (150 * $k)) 0.66
}
# Exact sizes for the taskbar, Explorer and the title bar, without the accent-coloured plate.
foreach ($t in 16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256) {
  Save-Logo "Square44x44Logo.targetsize-$t.png" $t $t 1.0
  Save-Logo "Square44x44Logo.targetsize-${t}_altform-unplated.png" $t $t 1.0
  Save-Logo "Square44x44Logo.targetsize-${t}_altform-lightunplated.png" $t $t 1.0
}
$source.Dispose()

# ---------------------------------------------------------------- the manifest

$xml = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'msix\AppxManifest.xml'))
$esc = { param($s) [Security.SecurityElement]::Escape($s) }
$xml = $xml.Replace('@NAME@', (& $esc $identity)).Replace('@PUBLISHER@', (& $esc $publisher)).Replace('@PUBLISHER_DISPLAY_NAME@', (& $esc $publisherName))
$xml = $xml.Replace('@VERSION@', $PackageVersion).Replace('@ARCH@', $Arch)
# Plan B: no exclusions and no unvirtualizedResources (the marked parts go; the same pattern as in
# extension/test/msstore.test.js).
if ($virtualization -eq 'full') { $xml = [regex]::Replace($xml, '<!--@unvirtualized-->[\s\S]*?<!--@/unvirtualized-->', '') }
if ($virtualization -eq 'full' -and $xml -match '<virtualization:|Name="unvirtualizedResources"') { throw 'msix: MSIX_VIRTUALIZATION=full left virtualization settings in the manifest' }
if ($xml -match '@[A-Z_]+@') { throw "msix: the manifest still holds $($Matches[0])" }
[IO.File]::WriteAllText((Join-Path $stage 'AppxManifest.xml'), $xml, (New-Object System.Text.UTF8Encoding $false))

# resources.pri, for the logos' scale and size variants. Indexed in a folder of their own: the
# whole build has thousands of files that are not resources.
$pri = Join-Path (Split-Path -Parent $App) "msix-pri-$Arch"
if (Test-Path $pri) { Remove-Item -Recurse -Force $pri }
New-Item -ItemType Directory -Force -Path $pri | Out-Null
Copy-Item -Recurse $assets (Join-Path $pri 'Assets')
Copy-Item (Join-Path $stage 'AppxManifest.xml') $pri
& $makepri createconfig /cf (Join-Path $pri 'priconfig.xml') /dq en-US /pv 10.0.0 /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'msix: makepri createconfig failed' }
& $makepri new /pr $pri /cf (Join-Path $pri 'priconfig.xml') /mn (Join-Path $pri 'AppxManifest.xml') /of (Join-Path $stage 'resources.pri') /o
if ($LASTEXITCODE -ne 0) { throw 'msix: makepri new failed' }

# ---------------------------------------------------------------- the package

New-Item -ItemType Directory -Force -Path $Out | Out-Null
$package = Join-Path (Resolve-Path $Out).Path "$Name.msix"
# MakeAppx names every file it packs: its output goes to a log, and only its end is shown on failure.
$log = Join-Path (Split-Path -Parent $App) "msix-$Arch.log"
& $makeappx pack /d $stage /p $package /o | Out-File -Encoding utf8 $log
if ($LASTEXITCODE -ne 0) { Get-Content $log -Tail 40 | Write-Host; throw 'msix: MakeAppx failed' }
Write-Host "msix: $package ($identity $PackageVersion $Arch, $virtualization virtualization)"
