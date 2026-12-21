#requires -Version 5.1
[CmdletBinding(SupportsShouldProcess=$true)]
param(
    [ValidateSet('check','diagnose','install','uninstall')][string]$Mode = 'check',
    [string]$CommandPath,
    [string]$DisplayName = 'OMNIFORM',
    [switch]$Json,
    [switch]$DryRun,
    [switch]$Force
)
$ErrorActionPreference = 'Stop'
$KeyPath = 'HKCU:\Software\Classes\*\shell\OMNIFORM'
$CommandKeyPath = "$KeyPath\command"

function Test-WindowsHost { return [Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT }
function Get-ResolvedCommand {
    if ([string]::IsNullOrWhiteSpace($CommandPath)) { return $null }
    $item = Get-Item -LiteralPath $CommandPath -ErrorAction Stop
    if ($item.PSIsContainer) { throw 'CommandPath must point to a file.' }
    return $item.FullName
}
function Get-RegistrationState {
    $key = Get-Item -LiteralPath $KeyPath -ErrorAction SilentlyContinue
    $command = if ($key) { (Get-ItemProperty -LiteralPath $CommandKeyPath -Name '(default)' -ErrorAction SilentlyContinue).'(default)' } else { $null }
    [ordered]@{
        platform = if (Test-WindowsHost) { 'windows' } else { 'not-windows' }
        powershell = $PSVersionTable.PSVersion.ToString()
        edition = $PSVersionTable.PSEdition
        architecture = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
        user_scope = $env:USERPROFILE
        registry_scope = 'HKCU (per-user; no elevation required)'
        registration_present = [bool]$key
        command_registered = [bool]$command
        command = $command
        mutation = 'explicit install/uninstall only'
    }
}
function Write-Report([object]$Report) {
    if ($Json) { $Report | ConvertTo-Json -Compress }
    else { $Report.GetEnumerator() | ForEach-Object { '{0}={1}' -f $_.Key, $_.Value } }
}
function Quote-Command([string]$Path) {
    # Explorer supplies the selected file as %1; never invoke cmd.exe or expand a shell.
    return ('"{0}" "%1"' -f $Path.Replace('"','\"'))
}
function Test-ExistingRegistration([string]$ExpectedCommand) {
    $actual = (Get-ItemProperty -LiteralPath $CommandKeyPath -Name '(default)' -ErrorAction SilentlyContinue).'(default)'
    return $null -eq $actual -or $actual -eq $ExpectedCommand
}

if (-not (Test-WindowsHost)) {
    if ($Mode -in @('check','diagnose')) {
        Write-Report ([ordered]@{ platform='not-windows'; supported=$false; mutation='none' })
        exit 0
    }
    throw 'This integration can only install on Windows.'
}
if ($Mode -eq 'diagnose') { $Mode = 'check' }

switch ($Mode) {
    'check' {
        Write-Report (Get-RegistrationState)
    }
    'install' {
        $resolved = Get-ResolvedCommand
        if (-not $resolved) { throw 'Install requires -CommandPath pointing to the OMNIFORM executable.' }
        $command = Quote-Command $resolved
        if (-not (Test-ExistingRegistration $command) -and -not $Force) {
            throw 'An existing non-OMNIFORM registration is present; use -Force only after inspecting it.'
        }
        $plan = [ordered]@{ mode=if ($DryRun -or $WhatIfPreference) { 'dry-run' } else { 'install' }; key=$KeyPath; command=$command; mutations=$false }
        if ($DryRun) { Write-Report $plan; break }
        if ($PSCmdlet.ShouldProcess($KeyPath, 'Create per-user Explorer context-menu registration')) {
            New-Item -Path $KeyPath -Force | Out-Null
            New-ItemProperty -Path $KeyPath -Name '(default)' -Value $DisplayName -PropertyType String -Force | Out-Null
            New-ItemProperty -Path $KeyPath -Name 'OmniformManaged' -Value 1 -PropertyType DWord -Force | Out-Null
            New-Item -Path $CommandKeyPath -Force | Out-Null
            New-ItemProperty -Path $CommandKeyPath -Name '(default)' -Value $command -PropertyType String -Force | Out-Null
            $result = Get-RegistrationState; $result['mutations'] = $true; Write-Report $result
        }
    }
    'uninstall' {
        $managed = $false
        try { $managed = ((Get-ItemProperty -LiteralPath $KeyPath -Name OmniformManaged -ErrorAction Stop).OmniformManaged -eq 1) } catch { }
        if ((Test-Path -LiteralPath $KeyPath) -and -not $managed -and -not $Force) {
            throw 'Registration is not marked OMNIFORM-managed; use -Force only after inspecting it.'
        }
        $plan = [ordered]@{ mode=if ($DryRun -or $WhatIfPreference) { 'dry-run' } else { 'uninstall' }; key=$KeyPath; mutations=$false }
        if ($DryRun) { Write-Report $plan; break }
        if ($PSCmdlet.ShouldProcess($KeyPath, 'Remove per-user Explorer context-menu registration')) {
            if (Test-Path -LiteralPath $KeyPath) { Remove-Item -LiteralPath $KeyPath -Recurse -Force }
            $plan['mutations'] = $true; Write-Report $plan
        }
    }
}
