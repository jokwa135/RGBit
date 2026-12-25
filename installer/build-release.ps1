param(
    [string]$Version = "",
    [string]$OutDir = "",
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)

if (-not $Version) {
    $m = Select-String -Path (Join-Path $Root 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $m) { throw "Could not read version from Cargo.toml" }
    $Version = $m.Matches[0].Groups[1].Value
}

if (-not $OutDir) {
    $OutDir = "D:\AI\Outputs\RGBit\release-$Version"
}

if (-not $SkipBuild) {
    Push-Location $Root
    try {
        Remove-Item Env:RGBAPP_NO_MANIFEST -ErrorAction SilentlyContinue
        cargo build --workspace --release
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    } finally {
        Pop-Location
    }
}

$ReleaseBin = Join-Path $Root 'target\release'
foreach ($exe in @('rgbit.exe', 'rgbit-ir.exe')) {
    if (-not (Test-Path (Join-Path $ReleaseBin $exe))) {
        throw "Missing release binary: $exe"
    }
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$StageParent = Join-Path $OutDir '_stage'
$Stage = Join-Path $StageParent 'RGBit'
if (Test-Path $StageParent) { Remove-Item -Recurse -Force $StageParent }
New-Item -ItemType Directory -Force -Path $Stage | Out-Null

# Binaries
Copy-Item -Force (Join-Path $ReleaseBin 'rgbit.exe') (Join-Path $Stage 'rgbit.exe')
Copy-Item -Force (Join-Path $ReleaseBin 'rgbit-ir.exe') (Join-Path $Stage 'rgbit-ir.exe')

# Optional PawnIO user-space DLL & modules (if present in local dist/)
$DistDir = Join-Path $Root 'dist'
foreach ($hw in @('PawnIOLib.dll', 'SmbusPIIX4.bin', 'SmbusI801.bin', 'LpcIO.bin')) {
    $src = Join-Path $DistDir $hw
    if (Test-Path $src) {
        Copy-Item -Force $src (Join-Path $Stage $hw)
    }
}

# Docs, license, icon, font licenses (never copy personal config.json or logs)
foreach ($doc in @('README.md', 'LICENSE', 'COPYING-GPL3')) {
    Copy-Item -Force (Join-Path $Root $doc) (Join-Path $Stage $doc)
}
Copy-Item -Force (Join-Path $Root 'assets\rgbit.ico') (Join-Path $Stage 'rgbit.ico')
$LicDir = Join-Path $Stage 'licenses'
New-Item -ItemType Directory -Force -Path $LicDir | Out-Null
Get-ChildItem (Join-Path $Root 'assets') -Filter '*-OFL.txt' | ForEach-Object {
    Copy-Item -Force $_.FullName (Join-Path $LicDir $_.Name)
}

# Safety verify no personal files leaked
$leaked = Get-ChildItem $Stage -Recurse -File | Where-Object { $_.Name -in @('config.json', 'config.json.backup', 'ir-config.json', 'rgbit.log', 'detect.txt') }
if ($leaked) {
    throw "Personal config/log leaked into stage: $($leaked.Name -join ', ')"
}

# 1. Portable ZIP
$ZipName = "RGBit-$Version-windows-x64-portable.zip"
$ZipPath = Join-Path $OutDir $ZipName
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
Compress-Archive -Path $Stage -DestinationPath $ZipPath -CompressionLevel Optimal

# 2. Inno Setup Installer (.exe)
$IsccCandidates = @(
    "D:\AI\Tools\InnoSetup6\ISCC.exe",
    "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
    "C:\Program Files\Inno Setup 6\ISCC.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
)
$Iscc = $null
$cmd = Get-Command iscc -ErrorAction SilentlyContinue
if ($cmd) { $Iscc = $cmd.Source }
if (-not $Iscc) {
    foreach ($c in $IsccCandidates) {
        if (Test-Path $c) { $Iscc = $c; break }
    }
}
if (-not $Iscc) {
    throw "Inno Setup (ISCC.exe) not found. Install Inno Setup 6 to D:\AI\Tools\InnoSetup6."
}

$IssPath = Join-Path $Root 'installer\rgbit.iss'
& $Iscc "/DAppVersion=$Version" "/DStageDir=$Stage" "/DOutputDirPath=$OutDir" $IssPath
if ($LASTEXITCODE -ne 0) { throw "ISCC failed with exit code $LASTEXITCODE" }

$SetupName = "RGBit-$Version-windows-x64-setup.exe"
$SetupPath = Join-Path $OutDir $SetupName
if (-not (Test-Path $SetupPath)) { throw "Expected installer missing: $SetupPath" }

# 3. SHA256SUMS.txt
$Lines = @()
foreach ($file in @($SetupName, $ZipName)) {
    $full = Join-Path $OutDir $file
    $hash = (Get-FileHash -Algorithm SHA256 $full).Hash.ToLower()
    $Lines += "$hash  $file"
}
$SumPath = Join-Path $OutDir 'SHA256SUMS.txt'
$Lines | Set-Content -Encoding utf8 $SumPath

# Clean temporary staging directory
Remove-Item -Recurse -Force $StageParent

Write-Output "SETUP=$SetupPath"
Write-Output "ZIP=$ZipPath"
Write-Output "SUMS=$SumPath"
Get-Content $SumPath
