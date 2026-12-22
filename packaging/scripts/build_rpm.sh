#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${1:-$ROOT/dist}"
VERSION="${OMNIFORM_VERSION:-0.1.0}"
DESKTOP="${OMNIFORM_DESKTOP:-$ROOT/target/desktop-release/app/omniform-desktop}"

if ! command -v rpmbuild >/dev/null 2>&1; then
    echo "rpmbuild not installed on this host; install rpm-build to produce .rpm packages" >&2
    exit 1
fi

cargo build --manifest-path "$ROOT/Cargo.toml" -p omniform --release --locked
command -v cmake >/dev/null || { echo "cmake is required to build the desktop application" >&2; exit 69; }
cmake -S "$ROOT/desktop" -B "$ROOT/target/desktop-release" -DCMAKE_BUILD_TYPE=Release -DBUILD_TESTING=OFF
cmake --build "$ROOT/target/desktop-release" --target omniform-desktop --parallel
[[ -x "$DESKTOP" ]] || { echo "missing desktop executable: $DESKTOP" >&2; exit 66; }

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
mkdir -p %{buildroot}/usr/bin %{buildroot}/usr/lib/omniform %{buildroot}/usr/share/applications
install -m 0755 $ROOT/target/release/omniform %{buildroot}/usr/bin/omniform
install -m 0755 $DESKTOP %{buildroot}/usr/lib/omniform/omniform-desktop
cat > %{buildroot}/usr/bin/omniform-desktop <<'LAUNCHER'
#!/usr/bin/env bash
exec /usr/lib/omniform/omniform-desktop "$@"
LAUNCHER
chmod 0755 %{buildroot}/usr/bin/omniform-desktop
install -m 0644 $ROOT/packaging/deb/omniform.desktop %{buildroot}/usr/share/applications/omniform.desktop

%post
if [ -x /usr/bin/omniform ]; then
    /usr/bin/omniform setup --check || true
fi

%files
/usr/bin/omniform
/usr/bin/omniform-desktop
/usr/lib/omniform/omniform-desktop
/usr/share/applications/omniform.desktop
EOF

rpmbuild --define "_topdir $TOPDIR" -bb "$TOPDIR/SPECS/omniform.spec"
mkdir -p "$OUT_DIR"
find "$TOPDIR/RPMS" -name '*.rpm' -exec cp {} "$OUT_DIR/" \;
ls -lh "$OUT_DIR"/*.rpm
