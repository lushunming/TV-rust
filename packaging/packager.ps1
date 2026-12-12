# 用 cargo-packager 生成 Windows 安装包（NSIS）。
#
# 与 package-windows.ps1 的关系：
#   package-windows.ps1  -> 便携目录 dist\TVRust-win-x64（zip 分发）
#   packager.ps1         -> 复用便携目录里的 jar / runtime，交给 cargo-packager
#                           打包成标准安装包（开始菜单、卸载项、图标、per-user 安装）
#
# 流程：
#   1. 调用 package-windows.ps1 -SkipZip 构建 TVRust.exe + spider-host-all.jar + jlink runtime
#   2. 把 jar / runtime / LICENSE 复制到 tv-rust\bundle-assets（cargo-packager 的 resources）
#   3. 在 tv-rust 目录执行 cargo-packager，产物输出到 dist\packager
#
# 用法：
#   powershell -ExecutionPolicy Bypass -File packaging\packager.ps1
#   powershell -ExecutionPolicy Bypass -File packaging\packager.ps1 -SkipPortable
#   powershell -ExecutionPolicy Bypass -File packaging\packager.ps1 -Formats nsis,wix
#
# 说明：
#   - libmpv 默认不随安装包分发（应用内「设置 → 播放器」按需下载），
#     需要离线分发时仍用 package-windows.ps1 -BundleLibMpv 出便携 zip。

[CmdletBinding()]
param(
    # cargo-packager 的格式列表，Windows 支持 nsis / wix。
    [string]$Formats = "nsis",
    # 跳过便携包构建，直接复用 dist\TVRust-win-x64。
    [switch]$SkipPortable,
    # 透传给 package-windows.ps1 的开关。
    [switch]$SkipCargoBuild,
    [switch]$SkipHostJar,
    [switch]$SkipLibMpv,
    [string]$Output = ""
)

$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$PortableDir = if ($Output) { $Output } else { Join-Path $Root "dist\TVRust-win-x64" }
$Stage = Join-Path $Root "tv-rust\bundle-assets"

function Get-PackagerExe {
    $cmd = Get-Command cargo-packager -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }

    $local = Join-Path $Root ".tools\cargo-packager\bin\cargo-packager.exe"
    if (Test-Path -LiteralPath $local -PathType Leaf) { return $local }

    throw @"
cargo-packager not found.
Install it with:  cargo install cargo-packager --locked
Or place cargo-packager.exe under: $Root\.tools\cargo-packager\bin\
"@
}

if (-not $SkipPortable) {
    $portableArgs = @{ SkipZip = $true }
    if ($SkipCargoBuild) { $portableArgs.SkipCargoBuild = $true }
    if ($SkipHostJar) { $portableArgs.SkipHostJar = $true }
    if ($SkipLibMpv) { $portableArgs.SkipLibMpv = $true }
    if ($Output) { $portableArgs.Output = $Output }
    & (Join-Path $PSScriptRoot "package-windows.ps1") @portableArgs
}

if (-not (Test-Path -LiteralPath $PortableDir -PathType Container)) {
    throw "Portable package not found: $PortableDir (run package-windows.ps1 first)"
}

$jar = Join-Path $PortableDir "spider-host-all.jar"
$runtime = Join-Path $PortableDir "runtime"
foreach ($p in @($jar, $runtime)) {
    if (-not (Test-Path -LiteralPath $p)) { throw "Missing bundle input: $p" }
}

Write-Host "staging resources -> $Stage"
if (Test-Path -LiteralPath $Stage) { Remove-Item -LiteralPath $Stage -Recurse -Force }
New-Item -ItemType Directory -Path $Stage -Force | Out-Null

Copy-Item -LiteralPath $jar -Destination $Stage -Force
Copy-Item -LiteralPath $runtime -Destination $Stage -Recurse -Force
foreach ($extra in @("LICENSE.txt", "version.txt")) {
    $src = Join-Path $PortableDir $extra
    if (Test-Path -LiteralPath $src -PathType Leaf) {
        Copy-Item -LiteralPath $src -Destination $Stage -Force
    }
}

$packager = Get-PackagerExe
Write-Host "cargo-packager: $packager"
Write-Host "formats       : $Formats"

Push-Location (Join-Path $Root "tv-rust")
try {
    & $packager --release --formats $Formats
    if ($LASTEXITCODE -ne 0) { throw "cargo-packager failed with exit code $LASTEXITCODE" }
} finally {
    Pop-Location
}

$outDir = Join-Path $Root "dist\packager"
Write-Host ""
Write-Host "done, artifacts in ${outDir}:"
Get-ChildItem -LiteralPath $outDir -File -ErrorAction SilentlyContinue |
    ForEach-Object { Write-Host ("  {0}  ({1} MB)" -f $_.Name, [math]::Round($_.Length / 1MB, 1)) }