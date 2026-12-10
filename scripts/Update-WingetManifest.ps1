# Writes the WinGet manifests for a built release zip: copies the newest version folder under
# winget/manifests/k/Kokfu/MirrorPilot to <Version>, sets the version, download URL and SHA-256.
# Does not submit anything; review the files, then open a PR on microsoft/winget-pkgs yourself.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string] $Version,
    [Parameter(Mandatory)][string] $Zip
)
$ErrorActionPreference = 'Stop'
$root = Join-Path $PSScriptRoot '..\winget\manifests\k\Kokfu\MirrorPilot'
$latest = Get-ChildItem $root -Directory | Sort-Object { [version]$_.Name } | Select-Object -Last 1
$target = Join-Path $root $Version
if ($latest.FullName -ne (Resolve-Path $target -ErrorAction SilentlyContinue)) {
    Copy-Item $latest.FullName $target -Recurse
}
$sha = (Get-FileHash -LiteralPath $Zip -Algorithm SHA256).Hash
foreach ($f in Get-ChildItem $target -Filter *.yaml) {
    $text = [IO.File]::ReadAllText($f.FullName)
    $text = $text -replace '(?m)^PackageVersion: .*$', "PackageVersion: $Version"
    $text = $text -replace 'download/v[\d.]+/mirrorpilot-v[\d.]+-windows-x64\.zip', "download/v$Version/mirrorpilot-v$Version-windows-x64.zip"
    $text = $text -replace '(?m)^(\s*InstallerSha256: ).*$', "`${1}$sha"
    [IO.File]::WriteAllText($f.FullName, $text)
}
Write-Host "Manifests for $Version written to $target (SHA-256 $sha). Check them with: winget validate `"$target`""
