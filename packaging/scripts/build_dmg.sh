#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${1:-$ROOT/dist}"
VERSION="${OMNIFORM_VERSION:-0.1.0}"

if [[ "$(uname -s)" != "Darwin" ]]; then
    echo "build_dmg.sh requires macOS (Darwin) and hdiutil" >&2
    exit 1
fi

cargo build --manifest-path "$ROOT/Cargo.toml" -p omniform --release --locked

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
APP="$STAGE/OMNIFORM.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$ROOT/target/release/omniform" "$APP/Contents/MacOS/omniform"
chmod 0755 "$APP/Contents/MacOS/omniform"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>OMNIFORM</string>
    <key>CFBundleIdentifier</key><string>org.omniform.app</string>
    <key>CFBundleVersion</key><string>${VERSION}</string>
    <key>CFBundleShortVersionString</key><string>${VERSION}</string>
    <key>CFBundleExecutable</key><string>omniform</string>
    <key>CFBundlePackageType</key><string>APPL</string>
</dict>
</plist>
EOF

mkdir -p "$OUT_DIR"
DMG_PATH="$OUT_DIR/OMNIFORM-${VERSION}.dmg"
hdiutil create -volname "OMNIFORM" -srcfolder "$STAGE" -ov -format UDZO "$DMG_PATH"
echo "built $DMG_PATH"
