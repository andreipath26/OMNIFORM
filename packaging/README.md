# OMNIFORM release and packaging

This directory contains release metadata, native packaging templates, validation
scripts, and fail-closed signing/checksum helpers. Every desktop installer must
consume both already-built binaries: `omniform` (CLI) and `omniform-desktop`
(Qt GUI). A package containing only the CLI is not a desktop release and must
not be published.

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
- `scripts/build_*.{sh,ps1}` — platform package builders; pass both `--cli` and
  `--desktop` to package prebuilt outputs. The desktop entry point must resolve
  to `omniform-desktop` on Linux, Windows, and macOS.
- `scripts/checksums.sh` — writes SHA-256 checksums for supplied artifacts.
- `scripts/sign-artifacts.sh` and `scripts/verify-signatures.sh` — detached
  signing and fail-closed verification hooks.

The scripts operate only on paths supplied by the caller. They do not download
tools, invoke package builders, or upload artifacts.

## Intended release flow

1. Build the CLI and the Qt desktop target (`omniform-desktop`) on the target
   runner.
2. Run the native builder(s), passing both prebuilt paths with `--cli` and
   `--desktop`.
3. Run `checksums.sh`, `validate_release.py --artifact-dir dist`, and the
   package smoke checks emitted by the CI matrix.
4. Sign only in a release environment with `OMNIFORM_SIGNING_KEY` configured,
   then run `verify-signatures.sh --required`.

Without a signing key, development signing may be skipped locally. Release CI
always uses `--required`; it fails closed when the private key, key ID, or GPG
tool is absent. CI validates every builder in a target-appropriate matrix and
must fail closed if a desktop package is CLI-only.

## Reproducibility

See `docs/releases/REPRODUCIBLE_BUILDS.md`. Release builds must run from an
immutable tag, avoid host-specific absolute paths, and retain source revision,
checksums, and signatures alongside the packages.
