# P04 platform integration boundary

This crate is dependency-free and does not implement file processing, CLI
commands, desktop widgets, or CI configuration. `src/lib.rs` selects the
target adapter with Rust `cfg` attributes and exposes capability discovery.

The compiled `integration` module provides explicit, user-scoped
`install(&IntegrationOptions)` and `uninstall(&IntegrationOptions)` operations:

- Linux: managed Nautilus script, KDE/Dolphin service menu, XFCE Thunar custom
  action, and per-user autostart entry.
- Windows: per-user Explorer registry verb, `.omniform` job-file association,
  and Start-menu ShellLink shortcut.
- macOS: per-user Finder Quick Action workflow and Services/Launch Services
  refresh.
- All target adapters expose a compiled native notification helper (`notify`)
  using `notify-send`, Windows Toast, or `osascript` respectively.

Every file registration is marked as OMNIFORM-managed. Uninstall refuses to
remove an unmanaged replacement unless `IntegrationOptions::force` is set.
The shell/PowerShell files under `integrations/` remain compatibility entry
points; they are not the source of truth for the compiled adapter.

Compile and run the standalone contract tests from this directory:

```sh
rustc --edition=2021 --test src/lib.rs -o /tmp/omniform-platform-tests
/tmp/omniform-platform-tests
```
