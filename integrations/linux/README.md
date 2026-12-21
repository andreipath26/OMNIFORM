# OMNIFORM Linux integration

The integration detects GNOME, KDE/Plasma, X11 and Wayland using standard
session variables and reports Nautilus/Dolphin availability. Detection is
read-only and never changes desktop configuration.

```sh
./omniform-linux-integration.sh --check
```

Templates can be rendered into an explicitly chosen absolute directory:

```sh
./omniform-linux-integration.sh --render-dir /tmp/omniform-templates
```

Only explicit installation writes files. It targets the current user's XDG
directories and refuses to overwrite an existing registration unless
`--force` is provided:

```sh
./omniform-linux-integration.sh --install
./omniform-linux-integration.sh --install --force
```

The generated registrations are a KDE service menu, a Nautilus script, and a
user autostart desktop entry. They invoke `OMNIFORM_EXECUTABLE` (default:
`omniform`) and do not evaluate selected filenames through a shell.
