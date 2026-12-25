# UI-S1.7 on Windows runners: the focus test presses real keys (SendInput), and those go to
# the foreground window, so the test window must be able to become it. Some runner images
# start with system UI in front that no ordinary process may take the foreground from. On
# windows-11-arm it was a "Microsoft account" dialog (process WWAHost) and, once that was
# closed, the Search panel (process SearchHost): both are top-level windows of class
# Windows.UI.Core.CoreWindow, and the test window stayed behind them whatever it tried
# (runs 51791313415, 51800059918, 51808926818).
#
# This clears such windows away and says what it found. As long as a top-level
# Windows.UI.Core.CoreWindow is in front, each one gets, in this order and one step per look:
# Escape (how a person dismisses Search or Start), WM_CLOSE, and then its process is stopped
# (never explorer). Anything else in front is left alone. The exit code is always 0: the
# focus test itself says whether it got the keyboard.
# usage: clear-front.ps1
$ErrorActionPreference = 'Continue'
# CI only: this presses Escape and closes system windows. Never on a person's own PC.
if ($env:GITHUB_ACTIONS -ne 'true') {
    Write-Error 'refusing to run outside GitHub Actions: this script closes the windows in front'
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
    [DllImport("user32.dll")]
    public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
}
"@

$WM_CLOSE = 0x0010
$VK_ESCAPE = 0x1B
$KEYEVENTF_KEYUP = 0x0002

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

# How many times each window was already looked at, by handle.
$looks = @{}
for ($round = 1; $round -le 12; $round++) {
    $front = Get-Front
    if (-not $front) {
        Write-Output ("look {0}: nothing in front" -f $round)
        break
    }
    Write-Output ("look {0}: in front: '{1}' class {2} process {3} ({4})" -f $round, $front.Title, $front.Class, $front.Process, $front.Id)
    if ($front.Class -ne 'Windows.UI.Core.CoreWindow') {
        Write-Output 'left alone: not system UI this script clears'
        break
    }
    $key = $front.Window.ToString()
    $looks[$key] = 1 + [int]$looks[$key]
    if ($looks[$key] -eq 1) {
        Write-Output 'pressing Escape'
        [S1Front]::keybd_event($VK_ESCAPE, 0, 0, [UIntPtr]::Zero)
        [S1Front]::keybd_event($VK_ESCAPE, 0, $KEYEVENTF_KEYUP, [UIntPtr]::Zero)
    } elseif ($looks[$key] -eq 2) {
        Write-Output 'asking it to close (WM_CLOSE)'
        [void][S1Front]::PostMessage($front.Window, $WM_CLOSE, [IntPtr]::Zero, [IntPtr]::Zero)
    } elseif ($front.Process -ne 'explorer' -and $front.Process -ne '?') {
        Write-Output ("stopping process {0} ({1})" -f $front.Process, $front.Id)
        Stop-Process -Id $front.Id -Force -ErrorAction Continue
    } else {
        Write-Output 'nothing more to try on this one'
        break
    }
    Start-Sleep -Seconds 2
}

$front = Get-Front
if ($front) {
    Write-Output ("now in front: '{0}' class {1} process {2}" -f $front.Title, $front.Class, $front.Process)
} else {
    Write-Output 'now in front: nothing'
}

# For the log: every visible top-level window with a title, front to back.
try {
    Add-Type -TypeDefinition @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class S1Windows {
    public delegate bool Callback(IntPtr window, IntPtr data);
    [DllImport("user32.dll")]
    public static extern bool EnumWindows(Callback callback, IntPtr data);
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr window);
    public static List<IntPtr> Visible() {
        List<IntPtr> list = new List<IntPtr>();
        EnumWindows(delegate(IntPtr window, IntPtr data) {
            if (IsWindowVisible(window)) { list.Add(window); }
            return true;
        }, IntPtr.Zero);
        return list;
    }
}
"@
    foreach ($window in [S1Windows]::Visible()) {
        $title = New-Object System.Text.StringBuilder 256
        $class = New-Object System.Text.StringBuilder 256
        [void][S1Front]::GetWindowText($window, $title, 256)
        [void][S1Front]::GetClassName($window, $class, 256)
        if ($title.Length -gt 0) {
            Write-Output ("  visible: '{0}' class {1}" -f $title.ToString(), $class.ToString())
        }
    }
} catch {
    Write-Output ("could not list the windows: {0}" -f $_)
}
exit 0
