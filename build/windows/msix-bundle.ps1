# Bundles Faustian's MSIX packages (one per architecture, made by msix.ps1 from the same version
# and identity) into one .msixbundle, the file to upload to Partner Center: the Store then gives
# each computer its own architecture. Unsigned, as the packages are; the Store signs it.
# Usage: msix-bundle.ps1 <folder with the .msix files> <version, or a package version a.b.c.0> <out file>
param([string]$From, [string]$Version, [string]$Out)
$ErrorActionPreference = 'Stop'

$makeappx = Get-ChildItem -Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Recurse -Filter makeappx.exe -ErrorAction SilentlyContinue |
  Where-Object { $_.FullName -match '\\x64\\' } | Sort-Object FullName -Descending | Select-Object -First 1
if (-not $makeappx) { throw 'msix-bundle: makeappx.exe was not found (the Windows SDK)' }

$packages = @(Get-ChildItem -Path $From -Filter '*.msix')
if (-not $packages.Count) { throw "msix-bundle: no .msix in $From" }
# MakeAppx bundles every file of a folder: the packages alone go in one.
$dir = Join-Path ([IO.Path]::GetTempPath()) "faustian-bundle-$PID"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
try {
  foreach ($p in $packages) { Copy-Item $p.FullName $dir }
  $bundleVersion = $Version
  if ($Version -notmatch '^\d+\.\d+\.\d+\.0$') {
    $bundleVersion = (& node (Join-Path $PSScriptRoot 'msix-version.js') $Version)
    if ($LASTEXITCODE -ne 0) { throw "msix-bundle: $Version has no package version" }
  }
  New-Item -ItemType Directory -Force -Path (Split-Path -Parent $Out) | Out-Null
  & $makeappx.FullName bundle /d $dir /p $Out /bv $bundleVersion /o
  if ($LASTEXITCODE -ne 0) { throw 'msix-bundle: MakeAppx failed' }
  Write-Host "msix-bundle: $Out ($($packages.Name -join ', '))"
} finally {
  Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
}
