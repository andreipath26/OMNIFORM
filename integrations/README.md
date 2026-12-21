# OMNIFORM integrations

Integration entry points are intentionally kept separate from the platform
capability modules. They are small, dependency-light fallbacks that can be
called by a future desktop shell or manually during development.

## Fallback contract

Each integration script accepts a file path and prints a deterministic message
when native registration is not available. It must not silently claim to have
installed a context menu, shortcut, notification provider, or background
service. Native registration belongs in a later platform-specific package.

The scripts currently provide diagnostics only and exit successfully so
installers and smoke tests can distinguish “integration not installed yet” from
“script failed to execute.”
