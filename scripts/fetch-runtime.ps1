# Fetches official MetaCubeX mihomo Windows x64 binary and Geo databases
# into src-tauri\binaries\ and src-tauri\runtime\ for local builds or CI.
#
# Usage:
#   .\scripts\fetch-runtime.ps1
#   $env:MIHOMO_VERSION = "v1.19.10"; .\scripts\fetch-runtime.ps1

$ErrorActionPreference = "Stop"

$RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$BinDir = Join-Path $RootDir "src-tauri\binaries"
$RuntimeDir = Join-Path $RootDir "src-tauri\runtime"

New-Item -ItemType Directory -Force -Path $BinDir, $RuntimeDir | Out-Null

$Headers = @{ "User-Agent" = "claude-sk-fetch-runtime" }
if ($env:GITHUB_TOKEN) {
    $Headers["Authorization"] = "Bearer $($env:GITHUB_TOKEN)"
}

if ($env:MIHOMO_VERSION) {
    $Tag = $env:MIHOMO_VERSION
} else {
    $Release = Invoke-RestMethod -Uri "https://api.github.com/repos/MetaCubeX/mihomo/releases/latest" -Headers $Headers
    $Tag = $Release.tag_name
}

if (-not $Tag) {
    throw "Failed to resolve MetaCubeX/mihomo release tag."
}

Write-Host "[fetch-runtime] Using MetaCubeX/mihomo $Tag"

$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("claude-sk-mihomo-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null

try {
    $ZipUrl = "https://github.com/MetaCubeX/mihomo/releases/download/$Tag/mihomo-windows-amd64-$Tag.zip"
    $ZipPath = Join-Path $TmpDir "mihomo.zip"
    Write-Host "[fetch-runtime] Downloading $ZipUrl ..."
    Invoke-WebRequest -Uri $ZipUrl -OutFile $ZipPath -Headers $Headers

    Expand-Archive -Path $ZipPath -DestinationPath $TmpDir -Force
    $Exe = Get-ChildItem -Path $TmpDir -Filter "*.exe" -Recurse | Select-Object -First 1
    if (-not $Exe) {
        throw "Could not find mihomo .exe inside downloaded archive."
    }

    Copy-Item -Path $Exe.FullName -Destination (Join-Path $BinDir "mihomo.exe") -Force

    $GeoBase = "https://github.com/MetaCubeX/meta-rules-dat/releases/download/latest"
    foreach ($Asset in @("geoip.dat", "geosite.dat", "country.mmdb")) {
        $AssetUrl = "$GeoBase/$Asset"
        Write-Host "[fetch-runtime] Downloading $Asset ..."
        Invoke-WebRequest -Uri $AssetUrl -OutFile (Join-Path $RuntimeDir $Asset) -Headers $Headers
    }
} finally {
    Remove-Item -Path $TmpDir -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host "[fetch-runtime] Done! Binaries and Geo databases are ready."
Get-ChildItem (Join-Path $BinDir "mihomo.exe"), (Join-Path $RuntimeDir "geoip.dat"), (Join-Path $RuntimeDir "geosite.dat"), (Join-Path $RuntimeDir "country.mmdb") | Select-Object Name, Length
