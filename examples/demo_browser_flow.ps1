<#
.SYNOPSIS
    Multi-device, size-independent automation demo using `mirrorpilot` (formerly `adb-mirror`).
.DESCRIPTION
    Runs the exact same workflow concurrently across ALL connected Android phones —
    even across different brands & screen sizes (OPPO 720x1612, Huawei 1080x2340, Xiaomi 1080x2400):
      1. Mirror & tile all online devices side-by-side
      2. Open Wikipedia's Rust article directly in Chrome (bypassing Dual Apps / browser choosers)
      3. Wait until the page finishes loading on every phone (wait-text)
      4. Scroll down & back up smoothly without misclicking any links
      5. Tap a visible link/button by text across all screen sizes (click-text)
      6. Capture a proof screenshot from every phone
#>

$ErrorActionPreference = "Stop"
$AdbMirror = Join-Path $env:LOCALAPPDATA "Programs\MirrorPilot\mirrorpilot.exe"
if (-not (Test-Path $AdbMirror)) {
    # On PATH (WinGet or install.ps1), or an older ADB Mirror install.
    $AdbMirror = if (Get-Command mirrorpilot -ErrorAction SilentlyContinue) { "mirrorpilot" } else { "adb-mirror" }
}

function Step($Title) {
    Write-Host "`n==> $Title" -ForegroundColor Cyan
}

Step "1. Check connected devices"
& $AdbMirror list

Step "2. Mirror all online devices concurrently & tile windows"
& $AdbMirror start --all
Start-Sleep -Seconds 2
& $AdbMirror tile

Step "3. Wake all phones & open Wikipedia in Chrome (--package chrome)"
& $AdbMirror broadcast key WAKEUP
& $AdbMirror broadcast open-url "https://en.m.wikipedia.org/wiki/Rust_(programming_language)" --package chrome

Step "4. Wait until 'Rust' appears on all devices"
& $AdbMirror broadcast wait-text "Rust" --timeout 15

Step "5. Scroll down twice & back up smoothly (zero misclicks)"
& $AdbMirror broadcast scroll up
Start-Sleep -Milliseconds 800
& $AdbMirror broadcast scroll up
Start-Sleep -Milliseconds 800
& $AdbMirror broadcast scroll down

Step "6. Click a link by visible text across all 3 different screen sizes ('Paradigms')"
$clickRes = & $AdbMirror broadcast click-text "Paradigms" --json | ConvertFrom-Json
$clickRes.results | ForEach-Object { Write-Host "  $($_.serial): $($_.message)" }

Step "7. Take a proof screenshot of every online phone"
Start-Sleep -Seconds 1
$status = & $AdbMirror status --json | ConvertFrom-Json
foreach ($dev in $status.status.devices | Where-Object { $_.online }) {
    & $AdbMirror screenshot $dev.serial
}

Write-Host "`nDemo complete! Run 'mirrorpilot open-shots' to view all saved screenshots." -ForegroundColor Green
