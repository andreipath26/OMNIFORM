#!/usr/bin/env sh
# OMNIFORM Linux integration. Diagnostics and rendering are non-mutating.
# Only --install writes XDG files, and it refuses overwrite without --force.
set -eu

PROGRAM=${OMNIFORM_EXECUTABLE:-omniform}

usage() {
    cat <<'EOF'
Usage:
  omniform-linux-integration.sh --check
  omniform-linux-integration.sh --render-dir ABSOLUTE_DIRECTORY
  omniform-linux-integration.sh --install [--force]

--check       Print detected desktop/session capabilities. Never writes.
--render-dir  Render templates into an explicitly chosen directory.
--install     Install to the current user's XDG config/data directories.
--force       Allow --install to replace existing OMNIFORM files.
EOF
}

desktop_name() {
    values=${XDG_CURRENT_DESKTOP:-}:${XDG_SESSION_DESKTOP:-}:${DESKTOP_SESSION:-}
    lower=$(printf '%s' "$values" | tr '[:upper:]' '[:lower:]')
    case "$lower" in
        *gnome*) printf '%s' gnome ;;
        *kde*|*plasma*) printf '%s' kde ;;
        ?*) printf '%s' other ;;
        *) printf '%s' unknown ;;
    esac
}

protocol_name() {
    case "${XDG_SESSION_TYPE:-}" in
        wayland) printf '%s' wayland ;;
        x11) printf '%s' x11 ;;
        *)
            [ -n "${WAYLAND_DISPLAY:-}" ] && { printf '%s' wayland; return; }
            [ -n "${DISPLAY:-}" ] && { printf '%s' x11; return; }
            printf '%s' unknown
            ;;
    esac
}

xdg_config_home() { printf '%s' "${XDG_CONFIG_HOME:-${HOME:?HOME is required}/.config}"; }
xdg_data_home() { printf '%s' "${XDG_DATA_HOME:-${HOME:?HOME is required}/.local/share}"; }

check() {
    printf 'platform=linux\n'
    printf 'desktop=%s\n' "$(desktop_name)"
    printf 'protocol=%s\n' "$(protocol_name)"
    printf 'dbus_session=%s\n' "${DBUS_SESSION_BUS_ADDRESS:+yes}${DBUS_SESSION_BUS_ADDRESS:-no}"
    printf 'nautilus=%s\n' "$(command -v nautilus >/dev/null 2>&1 && printf yes || printf no)"
    printf 'dolphin=%s\n' "$(command -v dolphin >/dev/null 2>&1 && printf yes || printf no)"
    printf 'config_home=%s\n' "$(xdg_config_home)"
    printf 'data_home=%s\n' "$(xdg_data_home)"
    printf 'registration=available\nmutation=requires--install\n'
}

write_file() {
    destination=$1
    content=$2
    if [ -e "$destination" ] && [ "${FORCE:-no}" != yes ]; then
        printf 'refusing to overwrite existing file: %s (use --force)\n' "$destination" >&2
        exit 1
    fi
    umask 022
    temporary=${destination}.tmp.$$
    printf '%s\n' "$content" > "$temporary"
    chmod 0644 "$temporary"
    mv -f "$temporary" "$destination"
}

render() {
    directory=$1
    case "$directory" in
        /*) ;;
        *) printf '%s\n' '--render-dir requires an absolute directory' >&2; exit 2 ;;
    esac
    mkdir -p "$directory"
    write_file "$directory/omniform-kde-servicemenu.desktop" "[Desktop Entry]
Type=Service
Name=Process with OMNIFORM
Comment=Open selected files with OMNIFORM
ServiceTypes=KonqPopupMenu/Plugin
MimeType=all/all;
Actions=omniform;

[Desktop Action omniform]
Name=Process with OMNIFORM
Exec=$PROGRAM %F"
    write_file "$directory/omniform-background.desktop" "[Desktop Entry]
Type=Application
Name=OMNIFORM background service
Exec=$PROGRAM --background
NoDisplay=true
X-GNOME-Autostart-enabled=true"
    write_file "$directory/omniform-nautilus-script" "#!/bin/sh
exec $PROGRAM \"\$@\""
    chmod 0755 "$directory/omniform-nautilus-script"
    printf 'rendered=%s\n' "$directory"
}

install() {
    [ -n "${HOME:-}" ] || { printf '%s\n' 'HOME is required for --install' >&2; exit 2; }
    data=$(xdg_data_home)
    config=$(xdg_config_home)
    mkdir -p "$data/kservices5" "$data/nautilus/scripts" "$config/autostart"
    render_dir=$(mktemp -d "${TMPDIR:-/tmp}/omniform-integration.XXXXXX")
    trap 'rm -rf "$render_dir"' EXIT HUP INT TERM
    render "$render_dir" >/dev/null
    write_file "$data/kservices5/omniform-kde-servicemenu.desktop" "$(sed -n '1,$p' "$render_dir/omniform-kde-servicemenu.desktop")"
    write_file "$config/autostart/omniform-background.desktop" "$(sed -n '1,$p' "$render_dir/omniform-background.desktop")"
    write_file "$data/nautilus/scripts/omniform" "$(sed -n '1,$p' "$render_dir/omniform-nautilus-script")"
    chmod 0755 "$data/nautilus/scripts/omniform"
    printf 'installed=true\nconfig=%s\ndata=%s\n' "$config" "$data"
    if command -v omniform >/dev/null 2>&1; then
        omniform setup --check || true
    fi
}

uninstall() {
    [ -n "${HOME:-}" ] || { printf '%s\n' 'HOME is required for --uninstall' >&2; exit 2; }
    data=$(xdg_data_home)
    config=$(xdg_config_home)
    rm -f "$data/kservices5/omniform-kde-servicemenu.desktop" \
          "$config/autostart/omniform-background.desktop" \
          "$data/nautilus/scripts/omniform"
    printf 'uninstalled=true\n'
}

mode=${1:---check}
case "$mode" in
    --check) [ "$#" -eq 1 ] || { usage >&2; exit 2; }; check ;;
    --render-dir) [ "$#" -eq 2 ] || { usage >&2; exit 2; }; render "$2" ;;
    --install)
        shift
        [ "${1:-}" = --force ] && { FORCE=yes; shift; } || FORCE=no
        [ "$#" -eq 0 ] || { usage >&2; exit 2; }
        install
        ;;
    --uninstall) [ "$#" -eq 1 ] || { usage >&2; exit 2; }; uninstall ;;
    --help|-h) usage ;;
    *) usage >&2; exit 2 ;;
esac
