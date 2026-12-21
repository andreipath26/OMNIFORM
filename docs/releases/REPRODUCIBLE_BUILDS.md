# Reproducible-build notes

The release workflow builds native package formats and fails closed when the
required detached-signing key is absent. macOS PKG builds additionally require
an Apple Installer signing identity. These requirements still define the
reproducible-build contract for every package job.

## Required inputs

- Build from an immutable Git tag and record the commit in the release manifest.
- Pin Rust, Qt, C/C++, WiX, LLVM, FFmpeg, LibreOffice, QPDF, and packaging tool
  versions used by each platform job.
- Use clean, documented runner images or containers.
- Keep all build-time dependencies explicit and license-reviewed.

## Normalization rules

- Set archive timestamps from `SOURCE_DATE_EPOCH`.
- Sort archive entries and use stable file permissions.
- Do not embed workspace paths, usernames, hostnames, or current time.
- Generate metadata from the canonical `packaging/release-manifest.toml`.
- Produce checksums after artifacts are finalized, before signatures are added.
- Record architecture, toolchain versions, source revision, and checksum file.

## Verification

Release CI should build the same tag twice in clean environments and compare
the resulting payloads byte-for-byte, or document and test an approved exception
for platform signing metadata. Code signing may make the final container
non-reproducible; the unsigned payload must remain reproducible and be retained
for verification.

## Signing policy

Signing is a release control, not a build fallback. The helper in
`packaging/scripts/sign-artifacts.sh` skips safely when no key is configured for
development runs. Publishing jobs must invoke it with `--required`, causing a
failure when the key or GPG is unavailable. No private key belongs in the
repository or workflow source.

## Qualification artifacts

Every package job writes a `build-manifest.json` containing the source revision,
platform, format, byte size, and SHA-256 digest of the installer.
`verify-checksums.sh` rejects missing, extra, malformed, or altered entries.
`verify-signatures.sh` rejects any release artifact without a valid detached
signature.

The release also contains a CycloneDX 1.5 SBOM generated from locked Cargo
metadata. `validate_sbom.py` requires a non-empty component set and the exact
checked-out revision in the SBOM metadata.

Linux DEB/RPM jobs exercise install, same-package upgrade/reinstall, CLI launch,
and removal. Windows MSI/EXE jobs exercise silent install, GUI/CLI payload and
shortcut checks, upgrade/reinstall, GUI smoke launch, and silent removal. DMG,
PKG, AppImage, Flatpak, and Arch jobs perform native payload validation; their
host package managers do not expose a common uninstall transaction in the
shared runner contract.
