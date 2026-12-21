#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${1:-$ROOT/dist}"
VERSION="${OMNIFORM_VERSION:-0.1.0}"

mkdir -p "$OUT_DIR"
cat > "$OUT_DIR/PKGBUILD" <<EOF
pkgname=omniform
pkgver=${VERSION}
pkgrel=1
pkgdesc="Offline-first, cross-platform file transformation platform"
arch=('x86_64' 'aarch64')
url="https://github.com/andreipath26/OMNIFORM"
license=('Apache-2.0')
depends=('gcc-libs')
optdepends=('ffmpeg: audio/video transformations' 'qpdf: PDF operations' 'imagemagick: image editing' 'pandoc: document conversion' 'libreoffice-fresh: office document conversion' 'perl-image-exiftool: metadata inspection/stripping')

build() {
  cargo build --manifest-path "$ROOT/Cargo.toml" -p omniform --release --locked
}

package() {
  install -Dm755 "$ROOT/target/release/omniform" "\$pkgdir/usr/bin/omniform"
  install -Dm644 "$ROOT/packaging/deb/omniform.desktop" "\$pkgdir/usr/share/applications/omniform.desktop"
}
EOF
echo "generated $OUT_DIR/PKGBUILD"
