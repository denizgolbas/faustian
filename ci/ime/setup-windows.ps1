# The input methods of the IME matrix on Windows (y78ybh; crates/faustian-app/tests/ime.rs), for
# the runner's own user: the Turkish Q and F layouts, Microsoft IME (Japanese), Microsoft Pinyin
# (Chinese, simplified) and the Microsoft Korean IME, each language's own input method, with
# nothing downloaded. What the runner has is written to OUT_DIR/engines.txt: the user's language
# list as it is set, the input methods (TSF text services) the system has, and the Windows
# language features installed. Only on a CI runner (s1-ime.yml): it changes the user's language
# list. Usage: setup-windows.ps1 OUT_DIR
param([Parameter(Mandatory = $true)][string] $Out)
$ErrorActionPreference = 'Stop'
if ($env:CI -ne 'true') {
  Write-Error "setup-windows.ps1: only on a CI runner (it changes the user's language list)"
  exit 2
}
New-Item -ItemType Directory -Force $Out | Out-Null
$engines = Join-Path $Out 'engines.txt'

$list = New-WinUserLanguageList 'en-US'
$list.Add('tr-TR')
$tr = $list | Where-Object LanguageTag -eq 'tr-TR'
$tr.InputMethodTips.Clear()
$tr.InputMethodTips.Add('041F:0000041F')
$tr.InputMethodTips.Add('041F:0001041F')
foreach ($tag in 'ja-JP', 'zh-Hans-CN', 'ko-KR') { $list.Add($tag) }
Set-WinUserLanguageList $list -Force

"== the user's language list, as set" | Out-File $engines -Encoding utf8
Get-WinUserLanguageList | Format-List LanguageTag, InputMethodTips | Out-String -Width 200 |
  Out-File $engines -Append -Encoding utf8

# The text services the system has, with the languages of their profiles.
"== TSF text services (HKLM CTF\TIP: service, language, profile)" | Out-File $engines -Append -Encoding utf8
$tips = 'HKLM:\SOFTWARE\Microsoft\CTF\TIP'
if (Test-Path $tips) {
  foreach ($tip in Get-ChildItem $tips) {
    $langs = Join-Path $tip.PSPath 'LanguageProfile'
    if (-not (Test-Path $langs)) { continue }
    foreach ($lang in Get-ChildItem $langs) {
      foreach ($profile in Get-ChildItem $lang.PSPath) {
        $desc = (Get-ItemProperty $profile.PSPath -ErrorAction SilentlyContinue).Description
        "$($tip.PSChildName) $($lang.PSChildName) $($profile.PSChildName) $desc" |
          Out-File $engines -Append -Encoding utf8
      }
    }
  }
}

"== Windows language features installed" | Out-File $engines -Append -Encoding utf8
Get-WindowsCapability -Online -Name 'Language.*' -ErrorAction SilentlyContinue |
  Where-Object State -eq 'Installed' | ForEach-Object { $_.Name } |
  Out-File $engines -Append -Encoding utf8

Get-Content $engines
