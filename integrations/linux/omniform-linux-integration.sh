#!/usr/bin/env sh
# OMNIFORM Linux integration. Diagnostics and rendering are non-mutating.
# Only --install/--uninstall mutate the current user's XDG profile.
set -eu

PROGRAM=${OMNIFORM_EXECUTABLE:-omniform}

usage() {
    cat <<'EOF'
Usage:
  omniform-linux-integration.sh --check
  omniform-linux-integration.sh --render-dir ABSOLUTE_DIRECTORY
  omniform-linux-integration.sh --install [--force]
  omniform-linux-integration.sh --uninstall [--force]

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
    printf 'registration=available\nmanaged_marker=X-OMNIFORM-Managed=true\nmutation=requires--install-or-uninstall\n'
}

shell_quote() {
    # Produce a single shell word without allowing executable paths to inject
    # commands into the generated Nautilus script.
    printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\"'\\\"'/g")"
}

desktop_quote() {
    value=$1
    value=$(printf '%s' "$value" | sed 's/\\/\\\\/g; s/"/\\"/g')
    printf '"%s"' "$value"
}

write_file() {
    destination=$1
    content=$2
    if [ -e "$destination" ] && [ "${FORCE:-no}" != yes ] && ! grep -q 'X-OMNIFORM-Managed=true' "$destination"; then
        printf 'refusing to overwrite unmanaged file: %s (use --force)\n' "$destination" >&2
        exit 1
    fi
    umask 022
    temporary=${destination}.tmp.$$
    printf '%s\n' "$content" > "$temporary"
    chmod 0644 "$temporary"
    mv -f "$temporary" "$destination"
}

assert_managed_or_missing() {
    path=$1
    [ -e "$path" ] || return 0
    [ "${FORCE:-no}" = yes ] || grep -q 'X-OMNIFORM-Managed=true' "$path" || {
        printf 'refusing to modify unmanaged file: %s (use --force)\n' "$path" >&2
        exit 1
    }
}

render() {
    directory=$1
    case "$directory" in
        /*) ;;
        *) printf '%s\n' '--render-dir requires an absolute directory' >&2; exit 2 ;;
    esac
    mkdir -p "$directory"
    desktop_exe=$(desktop_quote "$PROGRAM")
    write_file "$directory/omniform-kde-servicemenu.desktop" "[Desktop Entry]
Type=Service
X-OMNIFORM-Managed=true
Name=Process with OMNIFORM
Comment=Open selected files with OMNIFORM
ServiceTypes=KonqPopupMenu/Plugin
MimeType=all/all;
Actions=omniform;

[Desktop Action omniform]
Name=Process with OMNIFORM
Exec=$desktop_exe %F"
    write_file "$directory/omniform-background.desktop" "[Desktop Entry]
Type=Application
X-OMNIFORM-Managed=true
Name=OMNIFORM background service
Exec=$desktop_exe --background
NoDisplay=true
X-GNOME-Autostart-enabled=true"
    shell_exe=$(shell_quote "$PROGRAM")
    write_file "$directory/omniform-nautilus-script" "#!/bin/sh
# X-OMNIFORM-Managed=true
exec $shell_exe \"\$@\""
    chmod 0755 "$directory/omniform-nautilus-script"
    write_file "$directory/omniform-thunar-uca.xml" "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<!-- X-OMNIFORM-Managed=true -->
<actions><action><icon>system-run</icon><name>Process with OMNIFORM</name><command>$desktop_exe %F</command><patterns>*</patterns><directories/></action></actions>"
    printf 'rendered=%s\n' "$directory"
}

install() {
    [ -n "${HOME:-}" ] || { printf '%s\n' 'HOME is required for --install' >&2; exit 2; }
    data=$(xdg_data_home)
    config=$(xdg_config_home)
    mkdir -p "$data/kservices5" "$data/kservices6" "$data/nautilus/scripts" "$config/Thunar" "$config/autostart"
    for path in \
        "$data/kservices5/omniform-kde-servicemenu.desktop" \
        "$data/kservices6/omniform-kde-servicemenu.desktop" \
        "$config/autostart/omniform-background.desktop" \
        "$config/Thunar/uca.xml" \
        "$data/nautilus/scripts/omniform"; do
        assert_managed_or_missing "$path"
    done
    render_dir=$(mktemp -d "${TMPDIR:-/tmp}/omniform-integration.XXXXXX")
    trap 'rm -rf "$render_dir"' EXIT HUP INT TERM
    render "$render_dir" >/dev/null
    write_file "$data/kservices5/omniform-kde-servicemenu.desktop" "$(sed -n '1,$p' "$render_dir/omniform-kde-servicemenu.desktop")"
    write_file "$data/kservices6/omniform-kde-servicemenu.desktop" "$(sed -n '1,$p' "$render_dir/omniform-kde-servicemenu.desktop")"
    write_file "$config/autostart/omniform-background.desktop" "$(sed -n '1,$p' "$render_dir/omniform-background.desktop")"
    write_file "$data/nautilus/scripts/omniform" "$(sed -n '1,$p' "$render_dir/omniform-nautilus-script")"
    write_file "$config/Thunar/uca.xml" "$(sed -n '1,$p' "$render_dir/omniform-thunar-uca.xml")"
    chmod 0755 "$data/nautilus/scripts/omniform"
    printf 'installed=true\nconfig=%s\ndata=%s\nregistrations=nautilus,kservices5,kservices6,thunar,autostart\n' "$config" "$data"
}

uninstall() {
    [ -n "${HOME:-}" ] || { printf '%s\n' 'HOME is required for --uninstall' >&2; exit 2; }
    data=$(xdg_data_home)
    config=$(xdg_config_home)
    for path in \
        "$data/kservices5/omniform-kde-servicemenu.desktop" \
        "$data/kservices6/omniform-kde-servicemenu.desktop" \
        "$config/autostart/omniform-background.desktop" \
        "$config/Thunar/uca.xml" \
        "$data/nautilus/scripts/omniform"; do
        assert_managed_or_missing "$path"
    done
    for path in \
        "$data/kservices5/omniform-kde-servicemenu.desktop" \
        "$data/kservices6/omniform-kde-servicemenu.desktop" \
        "$config/autostart/omniform-background.desktop" \
        "$config/Thunar/uca.xml" \
        "$data/nautilus/scripts/omniform"; do
        [ -e "$path" ] || continue
        rm -f -- "$path"
    done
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
    --uninstall)
        shift
        [ "${1:-}" = --force ] && { FORCE=yes; shift; } || FORCE=no
        [ "$#" -eq 0 ] || { usage >&2; exit 2; }
        uninstall
        ;;
    --help|-h) usage ;;
    *) usage >&2; exit 2 ;;
esac
