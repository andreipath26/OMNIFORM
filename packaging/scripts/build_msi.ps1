param([string]$Cli = $env:OMNIFORM_CLI, [string]$Output = "dist", [string]$Version = $(if ($env:OMNIFORM_VERSION) {$env:OMNIFORM_VERSION} else {"0.1.0"}))
$ErrorActionPreference = 'Stop'
if (-not $Cli) { $Cli = 'target/release/omniform.exe' }
if (-not (Test-Path -LiteralPath $Cli -PathType Leaf)) { throw "Missing CLI: $Cli" }
$wix = Get-Command wix -ErrorAction SilentlyContinue
if (-not $wix) { throw 'WiX v4 (wix) is required' }
New-Item -ItemType Directory -Force -Path $Output | Out-Null
$template = Join-Path $PSScriptRoot '..\windows\installer.wxs.in'
$content = (Get-Content -Raw $template).Replace('{{VERSION}}', $Version).Replace('{{UPGRADE_CODE}}', '7D4E6F3C-2E5A-4F85-9D53-4EAF6D2C0F01').Replace('{{CLI}}', (Resolve-Path $Cli))
$work = Join-Path ([IO.Path]::GetTempPath()) ("omniform-wix-" + [guid]::NewGuid()); New-Item -ItemType Directory $work | Out-Null
try { $wxs = Join-Path $work 'installer.wxs'; Set-Content -LiteralPath $wxs -Value $content -Encoding UTF8; & $wix.Source build $wxs -o (Join-Path (Resolve-Path $Output) "OMNIFORM-$Version.msi"); if ($LASTEXITCODE) { exit $LASTEXITCODE } } finally { Remove-Item -LiteralPath $work -Recurse -Force }
