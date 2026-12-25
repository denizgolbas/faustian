# UI-S1.7 on Windows runners: the focus test presses real keys (SendInput), and those go to
# the foreground window, so the test window must be able to become it. Some runner images
# start with a system dialog in front that no ordinary process may take the foreground from:
# on windows-11-arm it was "Microsoft account" (class Windows.UI.Core.CoreWindow), and the
# test window stayed behind it whatever it tried (runs 51791313415 and 51800059918).
# This closes such a dialog and says what it found.
#
# Only a top-level Windows.UI.Core.CoreWindow that is not the shell's own is touched: it is
# asked to close (WM_CLOSE), and if it is still in front its process is stopped. The exit code
# is always 0: the focus test itself says whether it got the keyboard.
# usage: clear-front.ps1
$ErrorActionPreference = 'Continue'
# CI only: this closes a system dialog. It must never run on a person's own PC.
if ($env:GITHUB_ACTIONS -ne 'true') {
    Write-Error 'refusing to run outside GitHub Actions: this script closes the window in front'
    exit 2
}

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class S1Front {
    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetWindowText(IntPtr window, StringBuilder text, int max);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetClassName(IntPtr window, StringBuilder text, int max);
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
}
"@

$WM_CLOSE = 0x0010
# The shell's own CoreWindows (Start, search, the touch keyboard) are left alone.
$shell = @('explorer', 'ShellExperienceHost', 'StartMenuExperienceHost', 'SearchHost', 'SearchApp', 'TextInputHost')

function Get-Front {
    $window = [S1Front]::GetForegroundWindow()
    if ($window -eq [IntPtr]::Zero) { return $null }
    $processId = [uint32]0
    [void][S1Front]::GetWindowThreadProcessId($window, [ref]$processId)
    $title = New-Object System.Text.StringBuilder 256
    $class = New-Object System.Text.StringBuilder 256
    [void][S1Front]::GetWindowText($window, $title, 256)
    [void][S1Front]::GetClassName($window, $class, 256)
    $process = Get-Process -Id $processId -ErrorAction SilentlyContinue
    $name = '?'
    if ($process) { $name = $process.ProcessName }
    [pscustomobject]@{
        Window  = $window
        Title   = $title.ToString()
        Class   = $class.ToString()
        Id      = $processId
        Process = $name
    }
}

for ($round = 1; $round -le 6; $round++) {
    $front = Get-Front
    if (-not $front) {
        Write-Output ("round {0}: nothing in front" -f $round)
        break
    }
    Write-Output ("round {0}: in front: '{1}' class {2} process {3} ({4})" -f $round, $front.Title, $front.Class, $front.Process, $front.Id)
    if ($front.Class -ne 'Windows.UI.Core.CoreWindow' -or $shell -contains $front.Process) {
        Write-Output 'left alone: not a system dialog this script closes'
        break
    }
    if ($round % 2 -eq 1) {
        Write-Output 'asking it to close (WM_CLOSE)'
        [void][S1Front]::PostMessage($front.Window, $WM_CLOSE, [IntPtr]::Zero, [IntPtr]::Zero)
    } else {
        Write-Output ("stopping process {0} ({1})" -f $front.Process, $front.Id)
        Stop-Process -Id $front.Id -Force -ErrorAction Continue
    }
    Start-Sleep -Seconds 2
}

$front = Get-Front
if ($front) {
    Write-Output ("now in front: '{0}' class {1} process {2}" -f $front.Title, $front.Class, $front.Process)
} else {
    Write-Output 'now in front: nothing'
}
exit 0
