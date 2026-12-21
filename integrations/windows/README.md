# Windows integration

The PowerShell integration provides real host diagnostics, a per-user Explorer
context-menu registration, a `.omniform` job-file association, a Start-menu
shortcut contract, and an explicit toast-notification mode. It deliberately
writes only below `HKCU\Software\Classes` and the current user's Start Menu;
it never requires administrator rights or changes machine-wide settings.

The default is diagnostic-only:

```powershell
./omniform-windows-integration.ps1
./omniform-windows-integration.ps1 -Mode diagnose -Json
```

Installation and removal are explicit operations. `-WhatIf` is a dry run:

```powershell
./omniform-windows-integration.ps1 -Mode install -CommandPath C:\Path\omniform.exe -WhatIf
./omniform-windows-integration.ps1 -Mode install -CommandPath C:\Path\omniform.exe
./omniform-windows-integration.ps1 -Mode uninstall -WhatIf
./omniform-windows-integration.ps1 -Mode notify -Title 'Done' -Body 'Conversion complete'
```

The executable path is resolved and quoted before it is put in the registry.
No shell extension, network access, elevation or machine-wide registration is
performed.
