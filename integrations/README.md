# OMNIFORM integrations

Integration entry points are intentionally kept separate from the platform
capability modules. They are dependency-light, user-scoped installers and
diagnostic fallbacks that can be called by the desktop shell or manually.

## Shared contract

Each script defaults to a read-only check. Installation and removal require an
explicit mode, are limited to the current user, and mark every generated file
or registration as OMNIFORM-managed. An existing unmanaged registration is
never overwritten or removed unless `--force` is explicitly supplied. Install
operations preflight all targets before writing so an ownership failure cannot
leave a partial integration behind.

The compiled Rust adapters are the production API. The scripts provide the same
portable lifecycle contract for bootstrap, recovery, and environments where a
desktop shell cannot directly call the adapter. Native notifications are
available through the compiled adapter; Windows also exposes `-Mode notify` in
its PowerShell fallback.
