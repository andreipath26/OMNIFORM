# OMNIFORM release and packaging

This directory contains release metadata, packaging templates, validation scripts,
and safe signing/checksum helpers. The release workflow compiles the Rust CLI
and Qt desktop prototype, stages them as versioned platform artifacts, emits a
build manifest, and verifies checksums. It does not publish installers.

## Layout

- `release-manifest.toml` — canonical release metadata and artifact policy.
- `deb/` — Debian metadata templates.
- `appimage/` — AppImage desktop metadata and launcher template.
- `windows/` — Windows installer metadata template.
- `macos/` — macOS bundle metadata template.
- `scripts/validate_release.py` — validates metadata and template invariants.
- `scripts/stage_release.py` — stages CLI/desktop binaries and writes a build manifest.
- `scripts/checksums.sh` — writes SHA-256 checksums for supplied artifacts.
- `scripts/sign-artifacts.sh` — optional detached signing helper.

The scripts operate only on paths supplied by the caller. They do not download
tools, invoke package builders, or upload artifacts.

## Intended release flow

1. Build the CLI and desktop prototype on the target runner.
2. Stage both binaries with `packaging/scripts/stage_release.py`.
3. Run `python packaging/scripts/validate_release.py --artifact-dir dist`.
4. Sign only in a release environment with `OMNIFORM_SIGNING_KEY` configured.
5. Publish only after all build, validation, checksum, signing, and smoke jobs pass.

Without a signing key, development signing is skipped with an explicit message.
Any publishing job must use `--required`; that mode fails closed when the key or
signing tool is absent. This workflow does not publish or claim a release.

## Reproducibility

See `docs/releases/REPRODUCIBLE_BUILDS.md`. The current repository does not yet
produce installers. Future builders must pin toolchains, normalize archive
timestamps, sort archive entries, avoid host-specific absolute paths, and record
the source revision in the release manifest.
