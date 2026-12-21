# macOS integration

The shell integration provides real macOS/architecture diagnostics and an
explicit per-user Quick Action bundle under `~/Library/Services`. The bundle
contains a marked executable action and workflow metadata, and installation
refreshes the per-user Services cache. The default mode is diagnostic-only and
does not touch Launch Services, Finder preferences or user settings.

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
the per-user Services cache. It refuses to overwrite or remove an unmanaged
bundle unless `--force` is supplied. It does not use `sudo`, modify system
bundles or change global preferences.
