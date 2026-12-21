#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"; OUT_DIR="$ROOT/dist"; VERSION="${OMNIFORM_VERSION:-0.1.0}"; CLI="${OMNIFORM_CLI:-$ROOT/target/release/omniform}"
while (($#)); do case "$1" in --output) OUT_DIR="$2"; shift 2;; --version) VERSION="$2"; shift 2;; --cli) CLI="$2"; shift 2;; *) echo "unknown option: $1" >&2; exit 64;; esac; done
[[ "$(uname -s)" == Darwin ]] || { echo "build_pkg.sh requires macOS" >&2; exit 69; }; [[ -f "$CLI" ]] || { echo "missing CLI: $CLI" >&2; exit 66; }; command -v pkgbuild >/dev/null && command -v productbuild >/dev/null || { echo "pkgbuild and productbuild are required" >&2; exit 69; }
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT; ROOTPKG="$WORK/root"; mkdir -p "$ROOTPKG/usr/local/bin"; install -Dm755 "$CLI" "$ROOTPKG/usr/local/bin/omniform"; mkdir -p "$OUT_DIR"
pkgbuild --root "$ROOTPKG" --identifier org.omniform.pkg --version "$VERSION" --install-location / "$WORK/omniform-component.pkg"; sed "s/{{VERSION}}/$VERSION/g" "$ROOT/packaging/macos/distribution.xml.in" > "$WORK/distribution.xml"; productbuild --distribution "$WORK/distribution.xml" --package-path "$WORK" "$OUT_DIR/OMNIFORM-${VERSION}.pkg"
