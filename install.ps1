$ErrorActionPreference = "Stop"

$ProjectDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$ReleaseDir = Join-Path $ProjectDir "target\release"
$InstallDir = Join-Path $env:LOCALAPPDATA "adb-mirror"

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

# Support both installing from a cloned Cargo build (target\release\) AND a downloaded GitHub Release zip
if ((Test-Path (Join-Path $ReleaseDir "adb-mirror.exe")) -and (Test-Path (Join-Path $ReleaseDir "adb-mirror-gui.exe"))) {
    $BinDir = $ReleaseDir
} elseif ((Test-Path (Join-Path $ProjectDir "adb-mirror.exe")) -and (Test-Path (Join-Path $ProjectDir "adb-mirror-gui.exe"))) {
    $BinDir = $ProjectDir
} else {
    throw "Binaries not found in $ReleaseDir or $ProjectDir. Run 'cargo build --release' or extract the Release zip first."
}

$CliSrc = Join-Path $BinDir "adb-mirror.exe"
$GuiSrc = Join-Path $BinDir "adb-mirror-gui.exe"

Copy-Item $CliSrc (Join-Path $InstallDir "adb-mirror.exe") -Force
Copy-Item $GuiSrc (Join-Path $InstallDir "adb-mirror-gui.exe") -Force

# Generate a crisp 32x32 32-bit BGRA .ico file for the Desktop & Start Menu shortcuts
$IcoPath = Join-Path $InstallDir "adb-mirror.ico"
$w = 32; $h = 32
$ms = New-Object System.IO.MemoryStream
$bw = New-Object System.IO.BinaryWriter($ms)

# ICONDIR (6 bytes)
$bw.Write([uint16]0)   # reserved
$bw.Write([uint16]1)   # type: ICO
$bw.Write([uint16]1)   # count: 1 image

# Image size: BITMAPINFOHEADER(40) + XOR pixels(32*32*4 = 4096) + AND mask(32*4 = 128) = 4264
$imgSize = 40 + ($w * $h * 4) + ($h * 4)
# ICONDIRENTRY (16 bytes)
$bw.Write([byte]$w)
$bw.Write([byte]$h)
$bw.Write([byte]0)     # color count
$bw.Write([byte]0)     # reserved
$bw.Write([uint16]1)   # planes
$bw.Write([uint16]32)  # bpp
$bw.Write([uint32]$imgSize)
$bw.Write([uint32]22)  # offset = 6 + 16

# BITMAPINFOHEADER (40 bytes)
$bw.Write([uint32]40)
$bw.Write([int32]$w)
$bw.Write([int32]($h * 2)) # height * 2 for XOR + AND
$bw.Write([uint16]1)
$bw.Write([uint16]32)
$bw.Write([uint32]0)       # BI_RGB
$bw.Write([uint32]($w * $h * 4))
$bw.Write([int32]0)
$bw.Write([int32]0)
$bw.Write([uint32]0)
$bw.Write([uint32]0)

# Bottom-up BGRA pixels
for ($y = $h - 1; $y -ge 0; $y--) {
    for ($x = 0; $x -lt $w; $x++) {
        $inBody = ($x -ge 7 -and $x -le 24 -and $y -ge 2 -and $y -le 29)
        $inScreen = ($x -ge 9 -and $x -le 22 -and $y -ge 5 -and $y -le 25)
        $isHomeDot = ($x -ge 14 -and $x -le 17 -and $y -ge 27 -and $y -le 28)
        if ($inScreen) {
            $r = 16
            $g = [Math]::Min(215, 140 + $y * 3)
            $b = [Math]::Min(210, 120 + $x * 4)
            $a = 255
        } elseif ($isHomeDot) {
            $r = 148; $g = 163; $b = 184; $a = 255
        } elseif ($inBody) {
            $r = 30; $g = 41; $b = 59; $a = 255
        } else {
            $r = 0; $g = 0; $b = 0; $a = 0
        }
        $bw.Write([byte]$b)
        $bw.Write([byte]$g)
        $bw.Write([byte]$r)
        $bw.Write([byte]$a)
    }
}

# AND mask (all zeros since alpha channel handles transparency)
for ($i = 0; $i -lt ($h * 4); $i++) {
    $bw.Write([byte]0)
}
$bw.Flush()
[System.IO.File]::WriteAllBytes($IcoPath, $ms.ToArray())
$bw.Dispose()
$ms.Dispose()

# Create Desktop and Start Menu shortcuts
$WshShell = New-Object -ComObject WScript.Shell
$DesktopDir = [Environment]::GetFolderPath("Desktop")
$StartMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"

foreach ($TargetDir in @($DesktopDir, $StartMenuDir)) {
    if (Test-Path $TargetDir) {
        $LnkPath = Join-Path $TargetDir "ADB Mirror.lnk"
        $Shortcut = $WshShell.CreateShortcut($LnkPath)
        $Shortcut.TargetPath = Join-Path $InstallDir "adb-mirror-gui.exe"
        $Shortcut.WorkingDirectory = $InstallDir
        $Shortcut.IconLocation = "$IcoPath,0"
        $Shortcut.Description = "ADB Mirror - Lightweight multi-device Android screen mirroring"
        $Shortcut.Save()
        Write-Host "Created shortcut: $LnkPath"
    }
}

# Add InstallDir to User PATH if not already present
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if (-not $UserPath) { $UserPath = "" }
$Parts = $UserPath -split ";" | Where-Object { $_ -ne "" }
if ($Parts -notcontains $InstallDir) {
    $NewPath = ($Parts + $InstallDir) -join ";"
    [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
    Write-Host "Added to User PATH: $InstallDir"
} else {
    Write-Host "Already in User PATH: $InstallDir"
}

Write-Host "Installed binaries to: $InstallDir"
