# Install smoke tests for the Windows artifacts.
#   windows.ps1 -Kind zip  -File <zip>  -Version 0.0.1
#   windows.ps1 -Kind msix -File <msix> -Version 0.0.1 [-Wack] [-ReportDir <dir>]
# msix: sign a copy with a throwaway certificate made here and trusted on this machine only,
# install, run through the app execution alias, optionally run the Windows App Certification
# Kit, uninstall.
param(
  [Parameter(Mandatory)][ValidateSet('zip', 'msix')][string]$Kind,
  [Parameter(Mandatory)][string]$File,
  [Parameter(Mandatory)][string]$Version,
  [switch]$Wack,
  [string]$ReportDir = $env:RUNNER_TEMP
)
$ErrorActionPreference = 'Stop'
$File = (Resolve-Path $File).Path
$work = Join-Path ([IO.Path]::GetTempPath()) ("s8-smoke-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $work | Out-Null

function Test-Hello([string]$exe) {
  $got = & $exe --version
  if ($LASTEXITCODE -ne 0 -or $got -ne "s8-hello $Version") { throw "FAIL --version: exit $LASTEXITCODE, '$got'" }
  $log = Join-Path $work 'smoke.log'
  $p = Start-Process -FilePath $exe -ArgumentList '--smoke' -RedirectStandardOutput $log -RedirectStandardError "$log.err" -PassThru -NoNewWindow
  if (-not $p.WaitForExit(90000)) { $p.Kill(); throw 'FAIL the window did not quit in 90 s' }
  Get-Content $log | Write-Host
  if (-not (Select-String -Path $log -Pattern '"event":"first_frame"' -Quiet)) {
    Get-Content "$log.err" -Tail 30 | Write-Host
    throw 'FAIL no first frame'
  }
}

if ($Kind -eq 'zip') {
  Expand-Archive -Path $File -DestinationPath $work
  $exe = Get-ChildItem $work -Recurse -Filter 's8-hello.exe' | Select-Object -First 1
  Test-Hello $exe.FullName
  Write-Host "PASS zip $(Split-Path -Leaf $File)"
  exit 0
}

# ---- msix
$signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Recurse -Filter signtool.exe |
  Where-Object { $_.FullName -match '\\x64\\' } | Sort-Object FullName -Descending | Select-Object -First 1
$publisher = if ($env:MSIX_PUBLISHER) { $env:MSIX_PUBLISHER } else { 'CN=Faustian S8 Throwaway' }
$name = if ($env:MSIX_IDENTITY_NAME) { $env:MSIX_IDENTITY_NAME } else { 'Faustian.S8Hello' }
$cert = New-SelfSignedCertificate -Type Custom -Subject $publisher -KeyUsage DigitalSignature -FriendlyName 'S8 spike throwaway' `
  -CertStoreLocation 'Cert:\CurrentUser\My' -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
$password = [Guid]::NewGuid().ToString()
$pfx = Join-Path $work 'test.pfx'; $cer = Join-Path $work 'test.cer'
Export-PfxCertificate -Cert $cert -FilePath $pfx -Password (ConvertTo-SecureString $password -AsPlainText -Force) | Out-Null
Export-Certificate -Cert $cert -FilePath $cer | Out-Null
Import-Certificate -FilePath $cer -CertStoreLocation 'Cert:\LocalMachine\TrustedPeople' | Out-Null
$signed = Join-Path $work (Split-Path -Leaf $File)
Copy-Item $File $signed
& $signtool.FullName sign /fd SHA256 /f $pfx /p $password $signed | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'FAIL signtool' }
Remove-Item $pfx

try {
  Add-AppxPackage -Path $signed
  $p = Get-AppxPackage -Name $name
  if (-not $p) { throw 'FAIL the package is not installed' }
  Write-Host "installed $($p.PackageFullName)"
  $alias = Join-Path $env:LOCALAPPDATA 'Microsoft\WindowsApps\s8-hello.exe'
  foreach ($i in 1..30) { if (Test-Path $alias) { break }; Start-Sleep -Seconds 1 }
  if (-not (Test-Path $alias)) { throw "FAIL the alias is not there: $alias" }
  Test-Hello $alias
  Write-Host 'PASS msix installs and runs through its alias'

  if ($Wack) {
    $appcert = "${env:ProgramFiles(x86)}\Windows Kits\10\App Certification Kit\appcert.exe"
    if (-not (Test-Path $appcert)) { Write-Host 'WACK: SKIP, appcert.exe is not on this machine'; "WACK_RESULT=absent" >> $env:GITHUB_ENV }
    else {
      # WACK installs the package itself, so ours goes first.
      Get-AppxPackage -Name $name | Remove-AppxPackage
      $report = Join-Path $ReportDir 'wack-report.xml'
      if (Test-Path $report) { Remove-Item $report }
      $start = Get-Date
      & $appcert reset | Out-Null
      & $appcert test -appxpackagepath $signed -reportoutputpath $report
      $took = [int]((Get-Date) - $start).TotalSeconds
      if (-not (Test-Path $report)) { throw "FAIL WACK wrote no report (exit $LASTEXITCODE)" }
      [xml]$r = Get-Content $report
      $overall = $r.REPORT.OVERALL_RESULT
      Write-Host "WACK overall: $overall in $took s"
      foreach ($t in $r.SelectNodes('//TEST')) {
        $res = $t.RESULT.InnerText; if (-not $res) { $res = $t.RESULT }
        Write-Host ("  {0,-8} {1}" -f $res, $t.NAME)
        if ($res -ne 'PASS') { $t.SelectNodes('.//MESSAGE') | Select-Object -First 8 | ForEach-Object { Write-Host "           $($_.Text)" } }
      }
      "WACK_RESULT=$overall" >> $env:GITHUB_ENV
      "WACK_SECONDS=$took" >> $env:GITHUB_ENV
      if ($overall -eq 'FAIL') { throw 'FAIL WACK' }
    }
  }
}
finally {
  Get-AppxPackage -Name $name | Remove-AppxPackage -ErrorAction SilentlyContinue
  Get-ChildItem Cert:\LocalMachine\TrustedPeople | Where-Object { $_.Thumbprint -eq $cert.Thumbprint } | Remove-Item -ErrorAction SilentlyContinue
  Remove-Item "Cert:\CurrentUser\My\$($cert.Thumbprint)" -ErrorAction SilentlyContinue
}
if (Get-AppxPackage -Name $name) { throw 'FAIL the package is still installed' }
Write-Host "PASS msix $(Split-Path -Leaf $File)"
