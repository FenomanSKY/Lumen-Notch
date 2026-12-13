# [Diubah oleh Gemini - 2026-12-13] Skrip pemaketan rilis 1-biner Lumen Notch (OSS) & Lumen (Full) — Portable ZIP + Installer NSIS + SHA256SUMS
param(
    [ValidateSet("oss", "full")]
    [string]$Edition = "oss",
    [string]$Version = "3.0.0"
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$RelDir = Join-Path $Root "target\release"
$DistDir = Join-Path $Root "dist"

if ($Edition -eq "full") {
    $AppName = "Lumen"
    $RegKey = "Lumen"
    $ExeName = "lumen.exe"
    $Slug = "Lumen"
} else {
    $AppName = "Lumen Notch"
    $RegKey = "LumenNotch"
    $ExeName = "lumen-notch.exe"
    $Slug = "Lumen-Notch"
}

$StageDir = Join-Path $DistDir ("{0}-v{1}-win64" -f $Slug, $Version)
$ZipPath = Join-Path $DistDir ("{0}-v{1}-win64-portable.zip" -f $Slug, $Version)
$SetupPath = Join-Path $DistDir ("{0}-{1}-x64-setup.exe" -f $Slug, $Version)
$SumPath = Join-Path $DistDir ("SHA256SUMS-{0}.txt" -f $Edition)
$MainExe = Join-Path $RelDir $ExeName

if (-not (Test-Path $MainExe)) {
    throw "$ExeName belum dibangun di $RelDir. Jalankan cargo build --release terlebih dahulu."
}

New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
if (Test-Path $SetupPath) { Remove-Item -Force $SetupPath }
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

Copy-Item $MainExe (Join-Path $StageDir $ExeName)
Copy-Item (Join-Path $Root "LICENSE") (Join-Path $StageDir "LICENSE")
Copy-Item (Join-Path $Root "README.md") (Join-Path $StageDir "README.md")

Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $ZipPath -CompressionLevel Optimal

$makensis = @(
    (Get-Command makensis -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source),
    (Join-Path $env:LOCALAPPDATA "tauri\NSIS\makensis.exe"),
    "C:\Program Files (x86)\NSIS\makensis.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1

$hashTargets = @($MainExe, $ZipPath)
if ($makensis) {
    $nsi = Join-Path $PSScriptRoot "installer.nsi"
    & $makensis `
        "/DVERSION=$Version" `
        "/DAPP_NAME=$AppName" `
        "/DREG_KEY=$RegKey" `
        "/DEXE_NAME=$ExeName" `
        "/DSTAGE_DIR=$StageDir" `
        "/DOUT_FILE=$SetupPath" `
        $nsi
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $SetupPath)) {
        throw "NSIS makensis gagal membangun $SetupPath"
    }
    $hashTargets += $SetupPath
    $setupSizeKb = [math]::Round((Get-Item $SetupPath).Length / 1KB, 1)
    Write-Output ("INSTALLER: {0} ({1} KB)" -f $SetupPath, $setupSizeKb)
}

$hashes = $hashTargets | ForEach-Object {
    $h = Get-FileHash -Algorithm SHA256 -Path $_
    "{0}  {1}" -f $h.Hash.ToLowerInvariant(), (Split-Path -Leaf $_)
}
Set-Content -Path $SumPath -Value $hashes -Encoding ASCII

$zipSizeKb = [math]::Round((Get-Item $ZipPath).Length / 1KB, 1)
Write-Output ("PORTABLE:  {0} ({1} KB)" -f $ZipPath, $zipSizeKb)
Get-Content $SumPath
