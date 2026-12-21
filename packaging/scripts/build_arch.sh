#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"; OUT_DIR="$ROOT/dist"; VERSION="${OMNIFORM_VERSION:-0.1.0}"; CLI="${OMNIFORM_CLI:-$ROOT/target/release/omniform}"; BUILD=0
while (($#)); do case "$1" in --output) OUT_DIR="$2"; shift 2;; --version) VERSION="$2"; shift 2;; --cli) CLI="$2"; shift 2;; --build) BUILD=1; shift;; *) echo "unknown option: $1" >&2; exit 64;; esac; done
[[ -f "$CLI" ]] || { echo "missing CLI: $CLI" >&2; exit 66; }; WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT; mkdir -p "$WORK/src" "$OUT_DIR"; install -Dm755 "$CLI" "$WORK/src/omniform"; cp "$ROOT/packaging/deb/omniform.desktop" "$WORK/omniform.desktop"; sed "s/{{VERSION}}/$VERSION/g" "$ROOT/packaging/arch/PKGBUILD.in" > "$WORK/PKGBUILD"
if (( BUILD )); then command -v makepkg >/dev/null || { echo "makepkg is required for --build" >&2; exit 69; }; (cd "$WORK" && makepkg --syncdeps --noconfirm --clean); find "$WORK" -maxdepth 1 -name '*.pkg.tar.*' -exec cp -f {} "$OUT_DIR/" \;; else install -Dm644 "$WORK/PKGBUILD" "$OUT_DIR/PKGBUILD"; install -Dm755 "$WORK/src/omniform" "$OUT_DIR/omniform"; install -Dm644 "$WORK/omniform.desktop" "$OUT_DIR/omniform.desktop"; fi
