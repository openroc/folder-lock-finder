<#
.SYNOPSIS
Builds the portable Windows release package in dist/.

Run with:  powershell -ExecutionPolicy Bypass -File tools\make_release.ps1
#>

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# Cargo.toml declares the version; build.rs keeps the exe resources in step.
$cargo = Get-Content -Raw -Encoding UTF8 (Join-Path $root 'Cargo.toml')
$match = [regex]::Match($cargo, '(?m)^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"')
if (-not $match.Success) {
    throw 'Could not read the package version from Cargo.toml'
}
$version = $match.Groups[1].Value

# A running copy of the app locks its exe, so cargo cannot overwrite it.
Get-Process 'folder-lock-finder*' -ErrorAction SilentlyContinue | Stop-Process -Force

& cargo build --release
if ($LASTEXITCODE -ne 0) {
    throw 'cargo build --release failed'
}

$name = "folder-lock-finder-v$version-win-x64-portable"
$dist = Join-Path $root 'dist'
$dir = Join-Path $dist $name
$zip = "$dir.zip"
Remove-Item -Recurse -Force $dir, $zip -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $dir | Out-Null

foreach ($file in @('README.md', 'CHANGELOG.md', 'LICENSE')) {
    Copy-Item (Join-Path $root $file) (Join-Path $dir $file)
}
Copy-Item (Join-Path $root 'target\release\folder-lock-finder.exe') (Join-Path $dir 'folder-lock-finder.exe')
Copy-Item (Join-Path $root 'target\release\folder-lock-finder-cli.exe') (Join-Path $dir 'folder-lock-finder-cli.exe')

# Default colours; rename to theme.json and place beside the exe to use it.
$theme = @'
{
  "accent": "#6084f6",
  "blocked": "#ee746a",
  "opened": "#858fa6",
  "clear": "#5ebe8e"
}
'@
$utf8 = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText((Join-Path $dir 'theme.example.json'), $theme + "`r`n", $utf8)

$sums = foreach ($exe in @('folder-lock-finder.exe', 'folder-lock-finder-cli.exe')) {
    $hash = (Get-FileHash (Join-Path $dir $exe) -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $exe"
}
[System.IO.File]::WriteAllLines((Join-Path $dir 'SHA256SUMS.txt'), $sums, $utf8)

Compress-Archive -Path (Join-Path $dir '*') -DestinationPath $zip -CompressionLevel Optimal
$zipHash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()

Write-Output "Package: $zip"
Write-Output "SHA256:  $zipHash"
