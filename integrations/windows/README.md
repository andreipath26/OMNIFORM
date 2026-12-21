# Windows integration

The PowerShell integration provides real host diagnostics and a per-user
Explorer context-menu registration. It deliberately writes only below
`HKCU\Software\Classes`; it never requires administrator rights and never
changes machine-wide settings.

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
```

The executable path is resolved and quoted before it is put in the registry.
No shell extension, network access, elevation or machine-wide registration is
performed.
