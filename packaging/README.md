# OMNIFORM release and packaging

This directory contains release metadata, native packaging templates, validation
scripts, and safe signing/checksum helpers. Builders consume already-built CLI
and desktop binaries and never modify application sources. Every package is
staged with deterministic names, SHA-256 checksums, and (when a release key is
provided) a detached signature.

## Layout

- `release-manifest.toml` — canonical release metadata and artifact policy.
- `deb/` — Debian metadata templates.
- `appimage/` — AppImage desktop metadata and launcher template.
- `windows/` — Windows installer metadata template.
- `macos/` — macOS bundle metadata template.
- `flatpak/` — Flatpak manifest and desktop metadata.
- `arch/` — Arch `PKGBUILD` template.
- `scripts/validate_release.py` — validates metadata and template invariants.
- `scripts/stage_release.py` — stages CLI/desktop binaries and writes a build manifest.
- `scripts/build_*.{sh,ps1}` — platform package builders; pass `--cli` and
  `--desktop` to package prebuilt outputs.
- `scripts/checksums.sh` — writes SHA-256 checksums for supplied artifacts.
- `scripts/sign-artifacts.sh` and `scripts/verify-signatures.sh` — detached
  signing and fail-closed verification hooks.

The scripts operate only on paths supplied by the caller. They do not download
tools, invoke package builders, or upload artifacts.

## Intended release flow

1. Build the CLI and desktop prototype on the target runner.
2. Run the native builder(s), passing the prebuilt paths with `--cli` and
   `--desktop`.
3. Run `checksums.sh`, `validate_release.py --artifact-dir dist`, and the
   package smoke checks emitted by the CI matrix.
4. Sign only in a release environment with `OMNIFORM_SIGNING_KEY` configured,
   then run `verify-signatures.sh --required`.

Without a signing key, development signing is skipped with an explicit message.
Any publishing job must use `--required`; that mode fails closed when the key or
signing tool is absent. CI validates every builder in a tool-aware matrix and
does not publish from pull requests.

## Reproducibility

See `docs/releases/REPRODUCIBLE_BUILDS.md`. The current repository does not yet
produce installers. Future builders must pin toolchains, normalize archive
timestamps, sort archive entries, avoid host-specific absolute paths, and record
the source revision in the release manifest.
