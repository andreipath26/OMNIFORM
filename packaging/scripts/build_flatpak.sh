#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="$ROOT/dist"; VERSION="${OMNIFORM_VERSION:-0.1.0}"
CLI="${OMNIFORM_CLI:-$ROOT/target/release/omniform}"
DESKTOP="${OMNIFORM_DESKTOP:-$ROOT/target/desktop-release/app/omniform-desktop}"; BUILD=0
while (($#)); do
    case "$1" in
        --output) OUT_DIR="$2"; shift 2;; --version) VERSION="$2"; shift 2;;
        --cli) CLI="$2"; shift 2;; --desktop) DESKTOP="$2"; shift 2;;
        --build) BUILD=1; shift;; *) echo "unknown option: $1" >&2; exit 64;;
    esac
done
[[ -f "$CLI" ]] || { echo "missing CLI: $CLI" >&2; exit 66; }
[[ -f "$DESKTOP" ]] || { echo "missing desktop executable: $DESKTOP" >&2; exit 66; }
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK" "$OUT_DIR"
install -Dm755 "$CLI" "$WORK/omniform"
install -Dm755 "$DESKTOP" "$WORK/omniform-desktop"
cp "$ROOT/packaging/flatpak/org.omniform.OMNIFORM.desktop" "$WORK/"
cp "$ROOT/packaging/flatpak/org.omniform.OMNIFORM.metainfo.xml" "$WORK/"
sed "s/{{VERSION}}/$VERSION/g" "$ROOT/packaging/flatpak/org.omniform.OMNIFORM.yml.in" > "$WORK/org.omniform.OMNIFORM.yml"
if (( BUILD )); then
    command -v flatpak-builder >/dev/null || { echo "flatpak-builder is required" >&2; exit 69; }
    flatpak-builder --force-clean --disable-rofiles-fuse "$WORK/build" "$WORK/org.omniform.OMNIFORM.yml"
    command -v flatpak >/dev/null || exit 69
    flatpak build-export "$WORK/repo" "$WORK/build"
    flatpak build-bundle "$WORK/repo" "$OUT_DIR/OMNIFORM-${VERSION}.flatpak" org.omniform.OMNIFORM
else
    cp "$WORK/org.omniform.OMNIFORM.yml" "$OUT_DIR/"
fi
