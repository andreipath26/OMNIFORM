# Windows integration fallback

Explorer context-menu registration and toast notifications are not enabled by
this scaffold. The portable fallback is to invoke the OMNIFORM CLI or desktop
launcher directly. A future installer may add a signed Shell extension here.

`omniform-windows-integration.ps1 -Check` is diagnostic-only and makes no
registry changes.
