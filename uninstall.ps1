# MirrorPilot uninstaller (also run by Settings > Apps > MirrorPilot > Uninstall).
#
#   powershell -ExecutionPolicy Bypass -File uninstall.ps1             # programs only; asks about data
#   powershell -ExecutionPolicy Bypass -File uninstall.ps1 -KeepData   # programs only, no question
#   powershell -ExecutionPolicy Bypass -File uninstall.ps1 -RemoveData # programs and your data
#
# By default it removes only what install.ps1 added: the program files, the MirrorPilot
# shortcuts, the PATH entry and the Settings > Apps entry. Your data (settings, device names,
# saved PINs, automations, agent pause state and activity log in %LOCALAPPDATA%\adb-mirror,
# plus window size and theme in %APPDATA%\ADB Mirror) is deleted only if you say so.
# Screenshots in Pictures\ADB Mirror are always kept.
[CmdletBinding()]
param(
    [switch] $RemoveData,
    [switch] $KeepData,
    # Defaults to the folder this script is in.
    [string] $InstallDir = "",
    # For testing: where shortcuts and data live.
    [string] $DesktopDir = [Environment]::GetFolderPath("Desktop"),
    [string] $StartMenuDir = (Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"),
    [string] $DataDir = (Join-Path $env:LOCALAPPDATA "adb-mirror"),
    [string] $WindowStateDir = (Join-Path $env:APPDATA "ADB Mirror"),
    [switch] $NoPathUpdate,
    [switch] $NoUninstallEntry
)

$ErrorActionPreference = "Stop"

if ($RemoveData -and $KeepData) { throw "Use -RemoveData or -KeepData, not both." }

$Programs = @("mirrorpilot.exe", "mirrorpilot-gui.exe", "adb-mirror.exe", "adb-mirror-gui.exe", "uninstall.ps1")
$UninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\MirrorPilot"
# ($PSScriptRoot is empty in param() defaults under Windows PowerShell 5.1 -File.)
if (-not $InstallDir) { $InstallDir = Split-Path -Parent $MyInvocation.MyCommand.Path }
$InstallDir = [IO.Path]::GetFullPath($InstallDir).TrimEnd('\')

if (-not (Test-Path (Join-Path $InstallDir "mirrorpilot.exe")) -and -not (Test-Path (Join-Path $InstallDir "mirrorpilot-gui.exe"))) {
    throw "No MirrorPilot install found in $InstallDir."
}

foreach ($p in Get-Process -Name mirrorpilot, mirrorpilot-gui, adb-mirror, adb-mirror-gui -ErrorAction SilentlyContinue) {
    $exe = $null
    try { $exe = $p.Path } catch { }
    if ($exe -and $exe.StartsWith($InstallDir + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw "MirrorPilot is running. Close its window, and any 'mirrorpilot mcp' session in your AI app, then try again."
    }
}

# Ask before touching data, unless the choice was given on the command line.
$deleteData = [bool]$RemoveData
if (-not $RemoveData -and -not $KeepData -and (Test-Path $DataDir)) {
    Write-Host ""
    Write-Host "Also delete your MirrorPilot data? This removes settings, device names, saved PINs,"
    Write-Host "automations and the AI agent log in:"
    Write-Host "  $DataDir"
    Write-Host "Screenshots in Pictures are kept. This cannot be undone."
    $answer = Read-Host "Type YES to delete your data, or press Enter to keep it"
    $deleteData = ($answer -ceq "YES")
}

# 1. Shortcuts that point into this install.
$shell = New-Object -ComObject WScript.Shell
foreach ($dir in @($DesktopDir, $StartMenuDir)) {
    $lnk = Join-Path $dir "MirrorPilot.lnk"
    if ((Test-Path $lnk) -and ($shell.CreateShortcut($lnk).TargetPath -like "$InstallDir\*")) {
        Remove-Item $lnk -Force
        Write-Host "Removed shortcut: $lnk"
    }
}

# 2. PATH entry and Settings > Apps entry.
if (-not $NoPathUpdate) {
    $old = [Environment]::GetEnvironmentVariable("Path", "User")
    if ($old) {
        $keep = @(($old -split ';') | Where-Object { $_.Trim() -and ($_.Trim().TrimEnd('\') -ine $InstallDir) })
        $new = $keep -join ';'
        if ($new -ne $old) {
            [Environment]::SetEnvironmentVariable("Path", $new, "User")
            Write-Host "Removed $InstallDir from your PATH."
        }
    }
}
if (-not $NoUninstallEntry -and (Test-Path $UninstallKey)) {
    Remove-Item $UninstallKey -Recurse -Force
}

# 3. Program files: only the ones the installer put there.
foreach ($f in $Programs) {
    $p = Join-Path $InstallDir $f
    if (Test-Path $p -PathType Leaf) { Remove-Item $p -Force }
}
if (-not (Get-ChildItem $InstallDir -Force -ErrorAction SilentlyContinue)) {
    Remove-Item $InstallDir -Force
}
Write-Host "Removed MirrorPilot from $InstallDir."

# 4. Data, only when asked for.
if ($deleteData) {
    foreach ($d in @($DataDir, $WindowStateDir)) {
        if (Test-Path $d) {
            Remove-Item $d -Recurse -Force
            Write-Host "Deleted data folder: $d"
        }
    }
} elseif (Test-Path $DataDir) {
    Write-Host "Kept your data in $DataDir (delete that folder yourself if you no longer need it)."
}
