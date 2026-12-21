# OMNIFORM release and packaging scaffolding

This directory contains release metadata, packaging templates, validation scripts,
and safe signing/checksum helpers. It is intentionally scaffolding: it does not
claim to build or publish DEB, AppImage, MSI, or DMG installers.

## Layout

- `release-manifest.toml` — canonical release metadata and artifact policy.
- `deb/` — Debian metadata templates.
- `appimage/` — AppImage desktop metadata and launcher template.
- `windows/` — Windows installer metadata template.
- `macos/` — macOS bundle metadata template.
- `scripts/validate_release.py` — validates metadata and template invariants.
- `scripts/checksums.sh` — writes SHA-256 checksums for supplied artifacts.
- `scripts/sign-artifacts.sh` — optional detached signing helper.

The scripts operate only on paths supplied by the caller. They do not download
tools, invoke package builders, or upload artifacts.

## Intended release flow

1. Produce platform artifacts in a future, explicitly implemented build job.
2. Run `python packaging/scripts/validate_release.py`.
3. Generate checksums with `packaging/scripts/checksums.sh <artifact-dir>`.
4. Sign only in a release environment with `OMNIFORM_SIGNING_KEY` configured.
5. Publish the manifest, checksums, and signatures together.

Without a signing key, signing is skipped with an explicit message. CI must use
`--required` for a release that requires signatures; that mode fails closed when
the key or signing tool is absent.

## Reproducibility

See `docs/releases/REPRODUCIBLE_BUILDS.md`. The current repository does not yet
produce installers. Future builders must pin toolchains, normalize archive
timestamps, sort archive entries, avoid host-specific absolute paths, and record
the source revision in the release manifest.
