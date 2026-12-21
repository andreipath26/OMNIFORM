#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"; OUT_DIR="$ROOT/dist"; VERSION="${OMNIFORM_VERSION:-0.1.0}"; ARCH="$(uname -m)"; CLI="${OMNIFORM_CLI:-$ROOT/target/release/omniform}"
while (($#)); do case "$1" in --output) OUT_DIR="$2"; shift 2;; --version) VERSION="$2"; shift 2;; --arch) ARCH="$2"; shift 2;; --cli) CLI="$2"; shift 2;; *) echo "unknown option: $1" >&2; exit 64;; esac; done
[[ -f "$CLI" ]] || { echo "missing CLI: $CLI" >&2; exit 66; }; command -v appimagetool >/dev/null || { echo "appimagetool is required" >&2; exit 69; }
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT; APPDIR="$WORK/OMNIFORM.AppDir"; mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications"
install -Dm755 "$CLI" "$APPDIR/usr/bin/omniform"; install -Dm755 "$ROOT/packaging/appimage/AppRun.in" "$APPDIR/AppRun"; install -Dm644 "$ROOT/packaging/appimage/omniform.desktop" "$APPDIR/omniform.desktop"; install -Dm644 "$ROOT/packaging/appimage/omniform.desktop" "$APPDIR/usr/share/applications/omniform.desktop"
mkdir -p "$OUT_DIR"; ARCH="$ARCH" appimagetool "$APPDIR" "$OUT_DIR/OMNIFORM-${VERSION}-${ARCH}.AppImage"
