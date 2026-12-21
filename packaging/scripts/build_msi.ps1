param(
    [string]$OutDir = "dist",
    [string]$Version = "0.1.0"
)
$ErrorActionPreference = "Stop"

$Root = Resolve-Path (Join-Path $PSScriptRoot "..\..")
Push-Location $Root
try {
    cargo build -p omniform --release --locked
    if (-not (Get-Command wix -ErrorAction SilentlyContinue)) {
        Write-Error "WiX Toolset ('wix') not found on PATH; install WiX v4+ to build .msi packages."
        exit 1
    }
    New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
    Write-Output "Staged release binary at target\release\omniform.exe for MSI $Version in $OutDir"
} finally {
    Pop-Location
}
