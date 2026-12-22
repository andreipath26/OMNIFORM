param([string]$Cli = $env:OMNIFORM_CLI, [string]$Desktop = $env:OMNIFORM_DESKTOP, [string]$Output = "dist", [string]$Version = $(if ($env:OMNIFORM_VERSION) {$env:OMNIFORM_VERSION} else {"0.1.0"}))
$ErrorActionPreference = 'Stop'
if (-not $Cli) { $Cli = 'target/release/omniform.exe' }
if (-not $Desktop) {
    $Desktop = Get-ChildItem -LiteralPath 'target/desktop-release' -Filter 'omniform-desktop.exe' -File -Recurse -ErrorAction SilentlyContinue |
        Select-Object -First 1 -ExpandProperty FullName
}
if (-not (Test-Path -LiteralPath $Cli -PathType Leaf)) { throw "Missing CLI: $Cli" }
if (-not $Desktop -or -not (Test-Path -LiteralPath $Desktop -PathType Leaf)) { throw "Missing desktop application: $Desktop" }
$makensis = Get-Command makensis -ErrorAction SilentlyContinue
if (-not $makensis) { throw 'makensis is required' }
$windeployqt = Get-Command windeployqt -ErrorAction SilentlyContinue
if (-not $windeployqt) { throw 'windeployqt is required to package the Qt desktop runtime' }
New-Item -ItemType Directory -Force -Path $Output | Out-Null
$template = Join-Path $PSScriptRoot '..\windows\installer.nsi.in'
$work = Join-Path ([IO.Path]::GetTempPath()) ("omniform-nsis-" + [guid]::NewGuid()); New-Item -ItemType Directory $work | Out-Null
try {
    $stage = Join-Path $work 'payload'
    New-Item -ItemType Directory -Force -Path $stage | Out-Null
    Copy-Item -LiteralPath (Resolve-Path $Cli) -Destination (Join-Path $stage 'omniform.exe')
    $desktopExe = Join-Path $stage 'omniform-desktop.exe'
    Copy-Item -LiteralPath (Resolve-Path $Desktop) -Destination $desktopExe
    & $windeployqt.Source --release --compiler-runtime --no-translations --qmldir (Join-Path $PSScriptRoot '..\..\desktop\app') $desktopExe
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    $content = (Get-Content -Raw $template).Replace('{{VERSION}}', $Version).Replace('{{STAGE}}', $stage).Replace('{{OUTPUT}}', (Join-Path (Resolve-Path $Output) "OMNIFORM-$Version-setup.exe"))
    $nsis = Join-Path $work 'installer.nsi'
    Set-Content -LiteralPath $nsis -Value $content -Encoding UTF8
    & $makensis.Source $nsis
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
} finally { Remove-Item -LiteralPath $work -Recurse -Force }
