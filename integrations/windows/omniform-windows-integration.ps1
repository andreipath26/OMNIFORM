#requires -Version 5.1
[CmdletBinding(SupportsShouldProcess=$true)]
param(
    [ValidateSet('check','diagnose','install','uninstall','notify')][string]$Mode = 'check',
    [string]$CommandPath,
    [string]$DisplayName = 'OMNIFORM',
    [switch]$Json,
    [switch]$DryRun,
    [switch]$Force,
    [string]$Title = 'OMNIFORM',
    [string]$Body = 'OMNIFORM notification'
)
$ErrorActionPreference = 'Stop'
$KeyPath = 'HKCU:\Software\Classes\*\shell\OMNIFORM'
$CommandKeyPath = "$KeyPath\command"
$AssociationKeyPath = 'HKCU:\Software\Classes\.omniform'
$ProgIdKeyPath = 'HKCU:\Software\Classes\OMNIFORM.Job'
$ProgIdCommandKeyPath = "$ProgIdKeyPath\shell\open\command"
$ShortcutPath = Join-Path ([Environment]::GetFolderPath('StartMenu')) 'Programs\OMNIFORM.lnk'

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
        file_association = [bool](Get-Item -LiteralPath $AssociationKeyPath -ErrorAction SilentlyContinue)
        shortcut_present = Test-Path -LiteralPath $ShortcutPath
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
function Send-OmniformNotification([string]$NotificationTitle, [string]$NotificationBody) {
    $safeTitle = $NotificationTitle.Replace("'", "''")
    $safeBody = $NotificationBody.Replace("'", "''")
    $script = @"
`$null = [Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]
`$xml = [Windows.Data.Xml.Dom.XmlDocument]::new()
`$xml.LoadXml('<toast><visual><binding template="ToastGeneric"><text></text><text></text></binding></visual></toast>')
`$nodes = `$xml.GetElementsByTagName('text')
`$nodes.Item(0).AppendChild(`$xml.CreateTextNode('$safeTitle')) | Out-Null
`$nodes.Item(1).AppendChild(`$xml.CreateTextNode('$safeBody')) | Out-Null
`$toast = [Windows.UI.Notifications.ToastNotification]::new(`$xml)
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('OMNIFORM').Show(`$toast)
"@
    & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command $script
    if ($LASTEXITCODE -ne 0) { throw "notification failed with exit code $LASTEXITCODE" }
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
        foreach ($ownedKey in @($AssociationKeyPath, $ProgIdKeyPath)) {
            if (Test-Path -LiteralPath $ownedKey) {
                $owned = $false
                try { $owned = ((Get-ItemProperty -LiteralPath $ownedKey -Name OmniformManaged -ErrorAction Stop).OmniformManaged -eq 1) } catch { }
                if (-not $owned -and -not $Force) { throw "An existing non-OMNIFORM registration is present: $ownedKey" }
            }
        }
        $plan = [ordered]@{ mode=if ($DryRun -or $WhatIfPreference) { 'dry-run' } else { 'install' }; key=$KeyPath; association=$AssociationKeyPath; shortcut='Start Menu\Programs\OMNIFORM.lnk'; command=$command; mutations=$false }
        if ($DryRun) { Write-Report $plan; break }
        if ($PSCmdlet.ShouldProcess($KeyPath, 'Create per-user Explorer context-menu registration')) {
            New-Item -Path $KeyPath -Force | Out-Null
            New-ItemProperty -Path $KeyPath -Name '(default)' -Value $DisplayName -PropertyType String -Force | Out-Null
            New-ItemProperty -Path $KeyPath -Name 'OmniformManaged' -Value 1 -PropertyType DWord -Force | Out-Null
            New-Item -Path $CommandKeyPath -Force | Out-Null
            New-ItemProperty -Path $CommandKeyPath -Name '(default)' -Value $command -PropertyType String -Force | Out-Null
            New-Item -Path $AssociationKeyPath -Force | Out-Null
            New-ItemProperty -Path $AssociationKeyPath -Name '(default)' -Value 'OMNIFORM.Job' -PropertyType String -Force | Out-Null
            New-ItemProperty -Path $AssociationKeyPath -Name 'OmniformManaged' -Value 1 -PropertyType DWord -Force | Out-Null
            New-Item -Path "$AssociationKeyPath\OpenWithProgids" -Force | Out-Null
            New-ItemProperty -Path "$AssociationKeyPath\OpenWithProgids" -Name 'OMNIFORM.Job' -Value '' -PropertyType String -Force | Out-Null
            New-Item -Path "$ProgIdKeyPath\shell\open" -Force | Out-Null
            New-Item -Path $ProgIdCommandKeyPath -Force | Out-Null
            New-ItemProperty -Path $ProgIdKeyPath -Name '(default)' -Value 'OMNIFORM Job' -PropertyType String -Force | Out-Null
            New-ItemProperty -Path $ProgIdKeyPath -Name 'OmniformManaged' -Value 1 -PropertyType DWord -Force | Out-Null
            New-ItemProperty -Path $ProgIdCommandKeyPath -Name '(default)' -Value $command -PropertyType String -Force | Out-Null
            New-Item -ItemType Directory -Path (Split-Path -Parent $ShortcutPath) -Force | Out-Null
            $shell = New-Object -ComObject WScript.Shell
            $shortcut = $shell.CreateShortcut($ShortcutPath)
            $shortcut.TargetPath = $resolved
            $shortcut.WorkingDirectory = Split-Path -Parent $resolved
            $shortcut.Save()
            $result = Get-RegistrationState; $result['mutations'] = $true; Write-Report $result
        }
    }
    'uninstall' {
        $managed = $false
        try { $managed = ((Get-ItemProperty -LiteralPath $KeyPath -Name OmniformManaged -ErrorAction Stop).OmniformManaged -eq 1) } catch { }
        if ((Test-Path -LiteralPath $KeyPath) -and -not $managed -and -not $Force) {
            throw 'Registration is not marked OMNIFORM-managed; use -Force only after inspecting it.'
        }
        foreach ($ownedKey in @($AssociationKeyPath, $ProgIdKeyPath)) {
            if (Test-Path -LiteralPath $ownedKey) {
                $owned = $false
                try { $owned = ((Get-ItemProperty -LiteralPath $ownedKey -Name OmniformManaged -ErrorAction Stop).OmniformManaged -eq 1) } catch { }
                if (-not $owned -and -not $Force) { throw "Registration is not marked OMNIFORM-managed: $ownedKey" }
            }
        }
        $plan = [ordered]@{ mode=if ($DryRun -or $WhatIfPreference) { 'dry-run' } else { 'uninstall' }; key=$KeyPath; association=$AssociationKeyPath; shortcut='Start Menu\Programs\OMNIFORM.lnk'; mutations=$false }
        if ($DryRun) { Write-Report $plan; break }
        if ($PSCmdlet.ShouldProcess($KeyPath, 'Remove per-user Explorer context-menu registration')) {
            if (Test-Path -LiteralPath $KeyPath) { Remove-Item -LiteralPath $KeyPath -Recurse -Force }
            if (Test-Path -LiteralPath $AssociationKeyPath) { Remove-Item -LiteralPath $AssociationKeyPath -Recurse -Force }
            if (Test-Path -LiteralPath $ProgIdKeyPath) { Remove-Item -LiteralPath $ProgIdKeyPath -Recurse -Force }
            if (Test-Path -LiteralPath $ShortcutPath) {
                $shell = New-Object -ComObject WScript.Shell
                $shortcut = $shell.CreateShortcut($ShortcutPath)
                if ($shortcut.TargetPath -match '(?i)\\omniform(-desktop)?\.exe$') { Remove-Item -LiteralPath $ShortcutPath -Force }
            }
            $plan['mutations'] = $true; Write-Report $plan
        }
    }
    'notify' {
        Send-OmniformNotification $Title $Body
        Write-Report ([ordered]@{ platform='windows'; notification=$true; title=$Title })
    }
}
