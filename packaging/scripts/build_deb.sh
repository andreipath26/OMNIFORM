#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${1:-$ROOT/dist}"
VERSION="${OMNIFORM_VERSION:-0.1.0}"
ARCH="$(dpkg --print-architecture 2>/dev/null || echo amd64)"

cargo build --manifest-path "$ROOT/Cargo.toml" -p omniform --release --locked

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications"
cp "$ROOT/target/release/omniform" "$STAGE/usr/bin/omniform"
chmod 0755 "$STAGE/usr/bin/omniform"
cp "$ROOT/packaging/deb/omniform.desktop" "$STAGE/usr/share/applications/omniform.desktop"

sed -e "s/{{ARCHITECTURE}}/$ARCH/g" \
    -e "s/{{RUNTIME_DEPENDENCIES}}/libc6/g" \
    "$ROOT/packaging/deb/control.in" > "$STAGE/DEBIAN/control"
printf "Version: %s\n" "$VERSION" >> "$STAGE/DEBIAN/control"

cat > "$STAGE/DEBIAN/postinst" <<'EOF'
#!/usr/bin/env bash
set -e
if [ "$1" = "configure" ] && [ -x /usr/bin/omniform ]; then
    /usr/bin/omniform setup --check || true
fi
EOF
chmod 0755 "$STAGE/DEBIAN/postinst"

mkdir -p "$OUT_DIR"
DEB_PATH="$OUT_DIR/omniform_${VERSION}_${ARCH}.deb"
dpkg-deb --build --root-owner-group "$STAGE" "$DEB_PATH"
dpkg-deb --info "$DEB_PATH"
dpkg-deb --contents "$DEB_PATH"
