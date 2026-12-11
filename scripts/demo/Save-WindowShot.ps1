# Saves a pixel-exact PNG of the MirrorPilot window (no desktop around it).
#   .\scripts\demo\Save-WindowShot.ps1 -Out docs\assets\screens\devices-dark.png
# The README screens are 1280x721: a 1298x774 window on a 100%-scale monitor, title bar
# cropped (-CropTitle). Use -X/-Y to put the window on such a monitor (e.g. -X -1900).
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $Out,
    [string[]] $ProcessName = @('mirrorpilot-gui', 'adb-mirror-gui'),
    # Physical pixels. 0 = keep the current size.
    [int] $Width = 1440,
    [int] $Height = 900,
    # Top-left corner of the window, in physical pixels of the virtual screen.
    [int] $X = 40,
    [int] $Y = 30,
    # Keep only the bottom N rows (drops the title bar). 0 = keep everything.
    [int] $CropTitle = 0
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class MpShot {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int ht, uint flags);
    [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int attr, out RECT r, int size);
}
'@
[void][MpShot]::SetProcessDPIAware()
$proc = Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (!$proc) { throw 'MirrorPilot window not found.' }
$h = $proc.MainWindowHandle
[void][MpShot]::SetForegroundWindow($h)
if ($Width -gt 0 -and $Height -gt 0) {
    # Same size every time, so screenshots line up; SWP_NOZORDER = 0x4.
    [void][MpShot]::SetWindowPos($h, [IntPtr]::Zero, $X, $Y, $Width, $Height, 0x4)
    Start-Sleep -Milliseconds 600
}
Start-Sleep -Milliseconds 400
$r = New-Object MpShot+RECT
# DWMWA_EXTENDED_FRAME_BOUNDS = 9: the visible frame, without the invisible resize border.
[void][MpShot]::DwmGetWindowAttribute($h, 9, [ref]$r, [Runtime.InteropServices.Marshal]::SizeOf($r))
$w = $r.R - $r.L; $ht = $r.B - $r.T
$top = $r.T
if ($CropTitle -gt 0 -and $CropTitle -lt $ht) { $top = $r.B - $CropTitle; $ht = $CropTitle }
$bmp = New-Object Drawing.Bitmap $w, $ht
$g = [Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($r.L, $top, 0, 0, (New-Object Drawing.Size $w, $ht))
$dir = Split-Path -Parent $Out
if ($dir) { [void][IO.Directory]::CreateDirectory($dir) }
$bmp.Save($Out, [Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()
"Saved $Out ($w x $ht)"
