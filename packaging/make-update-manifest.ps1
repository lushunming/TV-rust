# Generate latest.json for TV-Rust self-update (installer mode).
# Assets: Windows NSIS setup .exe -> windows-x64, Ubuntu .deb -> linux-x64.
# Keep this file ASCII-only (PowerShell 5.1 reads UTF-8 without BOM as GBK).
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File packaging\make-update-manifest.ps1 `
#     -WindowsExe dist\packager\TVRust_1.0.2_x64-setup.exe `
#     -UbuntuDeb dist\packager\TVRust_1.0.2_amd64.deb `
#     -BaseUrl https://github.com/lushunming/TV-rust/releases/download/v1.0.2 `
#     -PageUrl https://github.com/lushunming/TV-rust/releases/tag/v1.0.2 `
#     -Notes "update notes" `
#     -Out dist\latest.json
[CmdletBinding()]
param(
    [string]$WindowsExe = "",
    [string]$UbuntuDeb = "",
    [string]$Version = "",
    [string]$BaseUrl = "",
    [string]$PageUrl = "",
    [string]$Notes = "",
    [string]$Out = ""
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot

if (-not $WindowsExe -and -not $UbuntuDeb) {
    throw "Pass at least one of -WindowsExe / -UbuntuDeb"
}

if (-not $Version) {
    $cargoToml = Join-Path $Root "tv-rust\Cargo.toml"
    if (Test-Path $cargoToml) {
        $m = Select-String -Path $cargoToml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
        if ($m) { $Version = $m.Matches[0].Groups[1].Value }
    }
}
if (-not $Version) { throw "Version is required (pass -Version or set Cargo.toml)" }
$Version = $Version.TrimStart('v', 'V')
if (-not $BaseUrl) { throw "Pass -BaseUrl" }
$BaseUrl = $BaseUrl.TrimEnd('/')
if (-not $PageUrl) { $PageUrl = "https://github.com/lushunming/TV-rust/releases/tag/v$Version" }
if (-not $Out) { $Out = Join-Path $Root "dist\latest.json" }

function New-Asset([string]$FilePath) {
    $full = [System.IO.Path]::GetFullPath($FilePath)
    if (-not (Test-Path -LiteralPath $full -PathType Leaf)) { throw "Installer not found: $full" }
    $size = (Get-Item -LiteralPath $full).Length
    $name = Split-Path -Leaf $full
    return [ordered]@{
        url  = "$BaseUrl/$name"
        size = $size
    }
}

$assets = [ordered]@{}
if ($WindowsExe) { $assets["windows-x64"] = New-Asset $WindowsExe }
if ($UbuntuDeb)  { $assets["linux-x64"]   = New-Asset $UbuntuDeb }

$manifest = [ordered]@{
    version  = $Version
    notes    = $Notes
    page_url = $PageUrl
    assets   = $assets
}
$json = $manifest | ConvertTo-Json -Depth 6
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText($Out, $json, $utf8NoBom)
Write-Host "manifest written: $Out"
Write-Host "  version : $Version"
Write-Host "  assets  : $($assets.Keys -join ', ')"
