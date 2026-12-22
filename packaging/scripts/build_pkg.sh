#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="$ROOT/dist"
VERSION="${OMNIFORM_VERSION:-0.1.0}"
CLI="${OMNIFORM_CLI:-$ROOT/target/release/omniform}"
DESKTOP="${OMNIFORM_DESKTOP:-$ROOT/target/desktop-release/app/omniform-desktop}"
IDENTITY="${OMNIFORM_MACOS_INSTALLER_IDENTITY:-}"

while (($#)); do
    case "$1" in
        --output) OUT_DIR="$2"; shift 2 ;;
        --version) VERSION="$2"; shift 2 ;;
        --cli) CLI="$2"; shift 2 ;;
        --desktop) DESKTOP="$2"; shift 2 ;;
        --identity) IDENTITY="$2"; shift 2 ;;
        *) echo "unknown option: $1" >&2; exit 64 ;;
    esac
done

[[ "$(uname -s)" == Darwin ]] || { echo "build_pkg.sh requires macOS" >&2; exit 69; }
[[ -f "$CLI" ]] || { echo "missing CLI: $CLI" >&2; exit 66; }
[[ -f "$DESKTOP" ]] || { echo "missing desktop executable: $DESKTOP" >&2; exit 66; }
command -v pkgbuild >/dev/null && command -v productbuild >/dev/null || {
    echo "pkgbuild and productbuild are required" >&2
    exit 69
}
[[ -n "$IDENTITY" ]] || {
    echo "an Apple Installer signing identity is required (--identity or OMNIFORM_MACOS_INSTALLER_IDENTITY)" >&2
    exit 78
}

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
ROOTPKG="$WORK/root"
APP="$ROOTPKG/Applications/OMNIFORM.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$ROOTPKG/usr/local/bin"
install -m 755 "$CLI" "$APP/Contents/MacOS/omniform"
install -m 755 "$DESKTOP" "$APP/Contents/MacOS/omniform-desktop"
install -m 755 "$CLI" "$ROOTPKG/usr/local/bin/omniform"
sed -e "s/{{VERSION}}/$VERSION/g" -e "s/{{BUILD_VERSION}}/$VERSION/g" \
    "$ROOT/packaging/macos/Info.plist.in" > "$APP/Contents/Info.plist"

if command -v macdeployqt >/dev/null; then
    macdeployqt "$APP" -always-overwrite
else
    echo "macdeployqt is required to deploy Qt frameworks into OMNIFORM.app" >&2
    exit 69
fi

test -x "$APP/Contents/MacOS/omniform"
test -x "$APP/Contents/MacOS/omniform-desktop"
mkdir -p "$OUT_DIR"
pkgbuild --root "$ROOTPKG" --identifier org.omniform.pkg --version "$VERSION" \
    --sign "$IDENTITY" --install-location / "$WORK/omniform-component.pkg"
sed "s/{{VERSION}}/$VERSION/g" "$ROOT/packaging/macos/distribution.xml.in" > "$WORK/distribution.xml"
productbuild --distribution "$WORK/distribution.xml" --package-path "$WORK" \
    --sign "$IDENTITY" "$OUT_DIR/OMNIFORM-${VERSION}.pkg"
