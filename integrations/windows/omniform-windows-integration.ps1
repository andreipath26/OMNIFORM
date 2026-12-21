[CmdletBinding(SupportsShouldProcess)]
param(
    [ValidateSet('diagnose', 'install', 'uninstall')]
    [string]$Mode = 'diagnose',
    [string]$CommandPath,
    [string]$DisplayName = 'OMNIFORM',
    [switch]$Json
)

$ErrorActionPreference = 'Stop'
$keyPath = 'HKCU:\Software\Classes\*\shell\OMNIFORM'
$commandKeyPath = "$keyPath\command"

function Test-WindowsHost { return [Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT }
function Get-Diagnostics {
    $isAdmin = $false
    try { $p = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent()); $isAdmin = $p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator) } catch { }
    [ordered]@{
        platform = if (Test-WindowsHost) { 'windows' } else { 'not-windows' }
        powershell = $PSVersionTable.PSVersion.ToString(); edition = $PSVersionTable.PSEdition
        architecture = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
        process_architecture = if ([Environment]::Is64BitProcess) { 'x64' } else { 'x86' }
        administrator = $isAdmin; user_scope = $env:USERPROFILE
        registry_scope = 'HKCU (per-user; no elevation required)'; registration_present = Test-Path $keyPath
        command_path = if ($CommandPath) { [IO.Path]::GetFullPath($CommandPath) } else { $null }
        default_mode = 'diagnose; no mutations'
    }
}
function Write-Report([hashtable]$Report) {
    if ($Json) { $Report | ConvertTo-Json -Compress } else { $Report.GetEnumerator() | ForEach-Object { '{0}={1}' -f $_.Key, $_.Value } }
}
function Quote-CmdPath([string]$Path) { return ('"' + $Path.Replace('"', '\"') + '" "%1"') }

if (-not (Test-WindowsHost)) { throw 'This integration can only run on Windows.' }
switch ($Mode) {
    'diagnose' { Write-Report (Get-Diagnostics) }
    'install' {
        if ([string]::IsNullOrWhiteSpace($CommandPath)) { throw 'Install requires -CommandPath pointing to the signed OMNIFORM executable.' }
        $resolved = (Resolve-Path -LiteralPath $CommandPath -ErrorAction Stop).Path
        if (-not (Test-Path -LiteralPath $resolved -PathType Leaf)) { throw 'CommandPath must point to a file.' }
        if ($PSCmdlet.ShouldProcess($keyPath, 'Create per-user Explorer context-menu registration')) {
            New-Item -Path $keyPath -Force | Out-Null
            New-ItemProperty -Path $keyPath -Name '(default)' -Value $DisplayName -PropertyType String -Force | Out-Null
            New-Item -Path $commandKeyPath -Force | Out-Null
            New-ItemProperty -Path $commandKeyPath -Name '(default)' -Value (Quote-CmdPath $resolved) -PropertyType String -Force | Out-Null
            Write-Report (Get-Diagnostics)
        } else { Write-Report ([ordered]@{ mode = 'dry-run'; would_register = $keyPath; mutations = $false }) }
    }
    'uninstall' {
        if ($PSCmdlet.ShouldProcess($keyPath, 'Remove per-user Explorer context-menu registration')) {
            if (Test-Path $keyPath) { Remove-Item -LiteralPath $keyPath -Recurse -Force }
            Write-Report ([ordered]@{ mode = 'uninstall'; removed = $true; mutations = $true })
        } else { Write-Report ([ordered]@{ mode = 'dry-run'; would_remove = $keyPath; mutations = $false }) }
    }
}
