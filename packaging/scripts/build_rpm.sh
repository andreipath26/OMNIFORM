#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${1:-$ROOT/dist}"
VERSION="${OMNIFORM_VERSION:-0.1.0}"

if ! command -v rpmbuild >/dev/null 2>&1; then
    echo "rpmbuild not installed on this host; install rpm-build to produce .rpm packages" >&2
    exit 1
fi

cargo build --manifest-path "$ROOT/Cargo.toml" -p omniform --release --locked

TOPDIR="$(mktemp -d)"
trap 'rm -rf "$TOPDIR"' EXIT
mkdir -p "$TOPDIR"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}

cat > "$TOPDIR/SPECS/omniform.spec" <<EOF
Name:           omniform
Version:        ${VERSION}
Release:        1%{?dist}
Summary:        OMNIFORM file transformation platform
License:        Apache-2.0
URL:            https://github.com/andreipath26/OMNIFORM

%description
Offline-first, cross-platform file transformation platform.

%install
mkdir -p %{buildroot}/usr/bin %{buildroot}/usr/share/applications
install -m 0755 $ROOT/target/release/omniform %{buildroot}/usr/bin/omniform
install -m 0644 $ROOT/packaging/deb/omniform.desktop %{buildroot}/usr/share/applications/omniform.desktop

%post
if [ -x /usr/bin/omniform ]; then
    /usr/bin/omniform setup --check || true
fi

%files
/usr/bin/omniform
/usr/share/applications/omniform.desktop
EOF

rpmbuild --define "_topdir $TOPDIR" -bb "$TOPDIR/SPECS/omniform.spec"
mkdir -p "$OUT_DIR"
find "$TOPDIR/RPMS" -name '*.rpm' -exec cp {} "$OUT_DIR/" \;
ls -lh "$OUT_DIR"/*.rpm
