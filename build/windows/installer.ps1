# Makes the Windows installer (faustian.iss, Inno Setup 6) from a built folder, then signs it when
# a certificate is given (sign.ps1). Inno Setup comes with GitHub's Windows runners; elsewhere it is
# installed with winget or Chocolatey. Without it the installer is skipped with a warning, and the
# zip is the only download (FAUSTIAN_REQUIRE_INSTALLER=1 makes that an error, as in the release).
# Usage: installer.ps1 <built folder> <version> <x64|arm64> <dist folder> <output name without .exe>
param([string]$App, [string]$Version, [string]$Arch, [string]$Dist, [string]$Name)
$ErrorActionPreference = 'Stop'

$iscc = @(
  "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
  "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
  "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) {
  $found = Get-Command iscc.exe -ErrorAction SilentlyContinue
  if ($found) { $iscc = $found.Source }
}
if (-not $iscc) {
  $msg = 'installer: Inno Setup 6 (ISCC.exe) was not found; only the zip is made'
  if ($env:FAUSTIAN_REQUIRE_INSTALLER -eq '1') { throw $msg }
  Write-Warning $msg
  exit 0
}

New-Item -ItemType Directory -Force -Path $Dist | Out-Null
$script = Join-Path $PSScriptRoot 'faustian.iss'
& $iscc /Q "/DAppDir=$((Resolve-Path $App).Path)" "/DAppVersion=$Version" "/DArch=$Arch" "/DOutDir=$((Resolve-Path $Dist).Path)" "/DOutName=$Name" $script
if ($LASTEXITCODE -ne 0) { throw 'ISCC failed' }
$out = Join-Path $Dist "$Name.exe"
Write-Host "installer: $out"
& (Join-Path $PSScriptRoot 'sign.ps1') $out
