#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="$ROOT/dist"
VERSION="${OMNIFORM_VERSION:-0.1.0}"
ARCH="$(uname -m)"
CLI="${OMNIFORM_CLI:-$ROOT/target/release/omniform}"
DESKTOP="${OMNIFORM_DESKTOP:-$ROOT/target/desktop-release/app/omniform-desktop}"
while (($#)); do
    case "$1" in
        --output) OUT_DIR="$2"; shift 2;;
        --version) VERSION="$2"; shift 2;;
        --arch) ARCH="$2"; shift 2;;
        --cli) CLI="$2"; shift 2;;
        --desktop) DESKTOP="$2"; shift 2;;
        *) echo "unknown option: $1" >&2; exit 64;;
    esac
done
[[ -f "$CLI" ]] || { echo "missing CLI: $CLI" >&2; exit 66; }
[[ -f "$DESKTOP" ]] || { echo "missing desktop executable: $DESKTOP" >&2; exit 66; }
command -v appimagetool >/dev/null || { echo "appimagetool is required" >&2; exit 69; }
command -v linuxdeployqt >/dev/null || { echo "linuxdeployqt is required to bundle Qt with the GUI" >&2; exit 69; }
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
APPDIR="$WORK/OMNIFORM.AppDir"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications"
install -Dm755 "$CLI" "$APPDIR/usr/bin/omniform"
install -Dm755 "$DESKTOP" "$APPDIR/usr/bin/omniform-desktop"
install -Dm755 "$ROOT/packaging/appimage/AppRun.in" "$APPDIR/AppRun"
install -Dm644 "$ROOT/packaging/appimage/omniform.desktop" "$APPDIR/omniform.desktop"
install -Dm644 "$ROOT/packaging/appimage/omniform.desktop" "$APPDIR/usr/share/applications/omniform.desktop"
linuxdeployqt "$APPDIR/usr/share/applications/omniform.desktop" -appimage
mkdir -p "$OUT_DIR"
ARCH="$ARCH" appimagetool "$APPDIR" "$OUT_DIR/OMNIFORM-${VERSION}-${ARCH}.AppImage"
