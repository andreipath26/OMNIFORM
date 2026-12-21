param([string]$Cli = $env:OMNIFORM_CLI, [string]$Desktop = $env:OMNIFORM_DESKTOP, [string]$Output = "dist", [string]$Version = $(if ($env:OMNIFORM_VERSION) {$env:OMNIFORM_VERSION} else {"0.1.0"}))
$ErrorActionPreference = 'Stop'
if (-not $Cli) { $Cli = 'target/release/omniform.exe' }
if (-not $Desktop) {
    $Desktop = Get-ChildItem -LiteralPath 'target/desktop-release' -Filter 'omniform-desktop.exe' -File -Recurse -ErrorAction SilentlyContinue |
        Select-Object -First 1 -ExpandProperty FullName
}
if (-not (Test-Path -LiteralPath $Cli -PathType Leaf)) { throw "Missing CLI: $Cli" }
if (-not $Desktop -or -not (Test-Path -LiteralPath $Desktop -PathType Leaf)) { throw "Missing desktop application: $Desktop" }
$wix = Get-Command wix -ErrorAction SilentlyContinue
if (-not $wix) { throw 'WiX v4 (wix) is required' }
$windeployqt = Get-Command windeployqt -ErrorAction SilentlyContinue
if (-not $windeployqt) { throw 'windeployqt is required to package the Qt desktop runtime' }
New-Item -ItemType Directory -Force -Path $Output | Out-Null
$template = Join-Path $PSScriptRoot '..\windows\installer.wxs.in'
$work = Join-Path ([IO.Path]::GetTempPath()) ("omniform-wix-" + [guid]::NewGuid()); New-Item -ItemType Directory $work | Out-Null
try {
    $stage = Join-Path $work 'payload'
    New-Item -ItemType Directory -Force -Path $stage | Out-Null
    Copy-Item -LiteralPath (Resolve-Path $Cli) -Destination (Join-Path $stage 'omniform.exe')
    $desktopExe = Join-Path $stage 'omniform-desktop.exe'
    Copy-Item -LiteralPath (Resolve-Path $Desktop) -Destination $desktopExe
    & $windeployqt.Source --release --compiler-runtime --no-translations --qmldir (Join-Path $PSScriptRoot '..\..\desktop\app') $desktopExe
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    $content = (Get-Content -Raw $template).Replace('{{VERSION}}', $Version).Replace('{{UPGRADE_CODE}}', '7D4E6F3C-2E5A-4F85-9D53-4EAF6D2C0F01').Replace('{{STAGE}}', $stage)
    $wxs = Join-Path $work 'installer.wxs'
    Set-Content -LiteralPath $wxs -Value $content -Encoding UTF8
    & $wix.Source build $wxs -o (Join-Path (Resolve-Path $Output) "OMNIFORM-$Version.msi")
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
} finally { Remove-Item -LiteralPath $work -Recurse -Force }
