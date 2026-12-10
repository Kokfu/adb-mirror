# Run from an idle, interactive Windows desktop. The benchmark opens and closes the GUI.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $CliPath,
    [Parameter(Mandatory)][string] $GuiPath,
    [ValidateRange(3, 30)][int] $Samples = 7,
    [ValidateRange(1000, 10000)][int] $IdleMilliseconds = 2500,
    [switch] $SkipGui
)

$ErrorActionPreference = 'Stop'
$cli = Get-Item -LiteralPath $CliPath
$gui = Get-Item -LiteralPath $GuiPath
$runRoot = Join-Path ([IO.Path]::GetTempPath()) ("android-mirror-benchmark-" + [Guid]::NewGuid())
[void][IO.Directory]::CreateDirectory($runRoot)
$versionArgs = '--version'

function New-LaunchInfo($executable, $profile, $arguments = '') {
    [void][IO.Directory]::CreateDirectory($profile)
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $executable.FullName
    $info.Arguments = $arguments
    $info.UseShellExecute = $false
    $info.WorkingDirectory = $profile
    # Windows profile and empty discovery paths keep this run away from real app data
    # and prevent auto-discovery from reaching connected devices.
    $info.EnvironmentVariables['LOCALAPPDATA'] = $profile
    $info.EnvironmentVariables['APPDATA'] = $profile
    $info.EnvironmentVariables['USERPROFILE'] = $profile
    $info.EnvironmentVariables['PATH'] = [Environment]::SystemDirectory
    $info.EnvironmentVariables.Remove('ADB_PATH')
    $info.EnvironmentVariables.Remove('SCRCPY_PATH')
    return $info
}

function Get-Summary([double[]] $values) {
    $sorted = @($values | Sort-Object)
    $middle = [int][Math]::Floor($sorted.Count / 2)
    $median = $sorted[$middle]
    if ($sorted.Count % 2 -eq 0) { $median = ($sorted[$middle - 1] + $median) / 2 }
    return [ordered]@{
        median = [Math]::Round($median, 2)
        min = [Math]::Round($sorted[0], 2)
        max = [Math]::Round($sorted[-1], 2)
        samples = @($values | ForEach-Object { [Math]::Round($_, 2) })
    }
}

try {
    $cliTimes = @()
    $guiTimes = @()
    $workingSet = @()
    $privateBytes = @()
    $version = ''
    for ($trial = 0; $trial -le $Samples; $trial++) {
        $info = New-LaunchInfo $cli (Join-Path $runRoot "cli-$trial") $versionArgs
        $info.CreateNoWindow = $true
        $info.RedirectStandardOutput = $true
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $child = [Diagnostics.Process]::Start($info)
        try {
            if (!$child.WaitForExit(5000)) { throw 'CLI version probe timed out.' }
            $elapsed = $timer.Elapsed.TotalMilliseconds
            $version = $child.StandardOutput.ReadToEnd().Trim()
            if ($child.ExitCode -ne 0 -or !$version) { throw 'CLI version probe failed.' }
            if ($trial -gt 0) { $cliTimes += $elapsed }
        } finally {
            if (!$child.HasExited) { $child.Kill(); $child.WaitForExit() }
            $child.Dispose()
        }
    }

    if (!$SkipGui) {
        if (Get-Process -Name 'adb-mirror-gui','mirrorpilot-gui' -ErrorAction SilentlyContinue) {
            throw 'Close the existing mirror desktop UI before measuring GUI startup, or pass -SkipGui.'
        }
        for ($trial = 0; $trial -le $Samples; $trial++) {
            $info = New-LaunchInfo $gui (Join-Path $runRoot "gui-$trial")
            $timer = [Diagnostics.Stopwatch]::StartNew()
            $child = [Diagnostics.Process]::Start($info)
            try {
                while ($true) {
                    $child.Refresh()
                    if ($child.HasExited) { throw 'GUI exited before creating a window.' }
                    if ($child.MainWindowHandle -ne [IntPtr]::Zero -and $child.WaitForInputIdle(5)) { break }
                    if ($timer.ElapsedMilliseconds -gt 10000) { throw 'No responsive GUI window after 10 seconds.' }
                    Start-Sleep -Milliseconds 10
                }
                $elapsed = $timer.Elapsed.TotalMilliseconds
                Start-Sleep -Milliseconds $IdleMilliseconds
                $child.Refresh()
                if ($child.HasExited) { throw 'GUI exited before the memory sample.' }
                if ($trial -gt 0) {
                    $guiTimes += $elapsed
                    $workingSet += $child.WorkingSet64 / 1MB
                    $privateBytes += $child.PrivateMemorySize64 / 1MB
                }
            } finally {
                if (!$child.HasExited -and (!$child.CloseMainWindow() -or !$child.WaitForExit(2000))) {
                    $child.Kill()
                    $child.WaitForExit()
                }
                $child.Dispose()
            }
        }
    }

    $report = [ordered]@{
        version = $version
        windows = [Environment]::OSVersion.Version.ToString()
        architecture = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
        cli_bytes = $cli.Length
        gui_bytes = $gui.Length
        cli_warm_process_to_exit_ms = Get-Summary $cliTimes
    }
    if (!$SkipGui) {
        $report.gui_warm_process_to_responsive_window_ms = Get-Summary $guiTimes
        $report.gui_idle_after_ms = $IdleMilliseconds
        $report.gui_idle_working_set_mib = Get-Summary $workingSet
        $report.gui_idle_private_bytes_mib = Get-Summary $privateBytes
    }
    $report | ConvertTo-Json -Depth 4
} finally {
    # Remove only the uniquely created benchmark profile and its owned contents.
    $tempPrefix = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    $target = [IO.Path]::GetFullPath((Get-Item -LiteralPath $runRoot).FullName)
    if ($target.StartsWith($tempPrefix, [StringComparison]::OrdinalIgnoreCase) -and
        [IO.Path]::GetFileName($target) -match '^android-mirror-benchmark-[0-9a-f-]{36}$') {
        Remove-Item -LiteralPath $target -Recurse -Force
    }
}
