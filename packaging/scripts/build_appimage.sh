#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${1:-$ROOT/dist}"
VERSION="${OMNIFORM_VERSION:-0.1.0}"
ARCH="$(uname -m)"

cargo build --manifest-path "$ROOT/Cargo.toml" -p omniform --release --locked

APPDIR="$(mktemp -d)/OMNIFORM.AppDir"
trap 'rm -rf "$(dirname "$APPDIR")"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications"

cp "$ROOT/target/release/omniform" "$APPDIR/usr/bin/omniform"
chmod 0755 "$APPDIR/usr/bin/omniform"
cp "$ROOT/packaging/deb/omniform.desktop" "$APPDIR/omniform.desktop"
cp "$ROOT/packaging/deb/omniform.desktop" "$APPDIR/usr/share/applications/omniform.desktop"

cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec "$HERE/usr/bin/omniform" "$@"
EOF
chmod 0755 "$APPDIR/AppRun"

mkdir -p "$OUT_DIR"
if command -v appimagetool >/dev/null 2>&1; then
    ARCH="$ARCH" appimagetool "$APPDIR" "$OUT_DIR/OMNIFORM-${VERSION}-${ARCH}.AppImage"
else
    echo "appimagetool not installed; staged AppDir layout verified at $APPDIR" >&2
    exit 1
fi
