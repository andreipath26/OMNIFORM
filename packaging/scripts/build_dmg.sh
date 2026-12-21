#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"; OUT_DIR="$ROOT/dist"; VERSION="${OMNIFORM_VERSION:-0.1.0}"; CLI="${OMNIFORM_CLI:-$ROOT/target/release/omniform}"
while (($#)); do case "$1" in --output) OUT_DIR="$2"; shift 2;; --version) VERSION="$2"; shift 2;; --cli) CLI="$2"; shift 2;; *) echo "unknown option: $1" >&2; exit 64;; esac; done
[[ "$(uname -s)" == Darwin ]] || { echo "build_dmg.sh requires macOS" >&2; exit 69; }; [[ -f "$CLI" ]] || { echo "missing CLI: $CLI" >&2; exit 66; }; WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
APP="$WORK/OMNIFORM.app"; mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"; install -Dm755 "$CLI" "$APP/Contents/MacOS/omniform"; sed -e "s/{{VERSION}}/$VERSION/g" -e "s/{{BUILD_VERSION}}/$VERSION/g" "$ROOT/packaging/macos/Info.plist.in" > "$APP/Contents/Info.plist"
mkdir -p "$OUT_DIR"; hdiutil create -quiet -volname OMNIFORM -srcfolder "$APP" -ov -format UDZO "$OUT_DIR/OMNIFORM-${VERSION}.dmg"
