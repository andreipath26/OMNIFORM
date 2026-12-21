# macOS integration

The shell integration provides real macOS/architecture diagnostics and an
explicit per-user Quick Action template under `~/Library/Services`. The
default mode is diagnostic-only and does not touch Launch Services, Finder
preferences or user settings.

```sh
./omniform-macos-integration.sh
./omniform-macos-integration.sh --mode diagnose --json
```

Install or remove only when explicitly requested:

```sh
./omniform-macos-integration.sh --mode install --app-path /Applications/OMNIFORM.app/Contents/MacOS/omniform
./omniform-macos-integration.sh --mode uninstall
```

The installer writes only the current user's Quick Action bundle and refreshes
the per-user Services cache. It does not use `sudo`, modify system bundles or
change global preferences.
