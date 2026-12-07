param(
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"

$repoRoot = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$distDir = Join-Path $repoRoot "dist"
$stageDir = Join-Path $distDir "msix-stage"

if (-not $SkipBuild) {
    Push-Location $repoRoot
    cargo build --release -p the-helper
    if ($LASTEXITCODE -ne 0) {
        Pop-Location
        exit $LASTEXITCODE
    }
    Pop-Location
}

& (Join-Path $PSScriptRoot "generate-icons.ps1")

$exePath = Join-Path $repoRoot "target\release\the-helper.exe"
if (-not (Test-Path $exePath)) {
    throw "Release binary not found: $exePath"
}

$makeappx = Get-Command makeappx.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
if (-not $makeappx) {
    $makeappx = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\makeappx.exe" -ErrorAction SilentlyContinue |
        Sort-Object FullName -Descending |
        Select-Object -First 1 -ExpandProperty FullName
}
if (-not $makeappx) {
    throw "makeappx.exe not found. Please install Windows 10/11 SDK."
}

if (Test-Path $stageDir) {
    Remove-Item -Recurse -Force $stageDir
}
New-Item -ItemType Directory -Force -Path (Join-Path $stageDir "assets") | Out-Null

Copy-Item $exePath (Join-Path $stageDir "the-helper.exe")
Copy-Item (Join-Path $PSScriptRoot "AppxManifest.xml") (Join-Path $stageDir "AppxManifest.xml")
Copy-Item (Join-Path $repoRoot "assets\icons\*.png") (Join-Path $stageDir "assets\")

$msixOut = Join-Path $distDir "the-helper_0.1.0.0_x64.msix"
if (Test-Path $msixOut) {
    Remove-Item -Force $msixOut
}

& $makeappx pack /d $stageDir /p $msixOut /o
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

Write-Output "MSIX packaged successfully: $msixOut"
