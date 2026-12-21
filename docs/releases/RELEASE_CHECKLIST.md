# OMNIFORM release checklist

This checklist is intentionally not a release claim. The build workflow now
produces unsigned CLI and desktop prototype artifacts; publishing remains
blocked until every required control below is satisfied.

- [x] Build the Rust CLI and desktop prototype on each supported CI platform.
- [x] Stage versioned binaries and emit a per-platform build manifest.
- [x] Generate and validate `SHA256SUMS` in CI.
- [x] Validate staged artifact names, sizes, and digests.
- [ ] Produce DEB and AppImage artifacts on qualified Linux runners.
- [ ] Produce MSI artifact with a pinned WiX toolchain.
- [ ] Produce DMG artifact with a pinned macOS toolchain.
- [ ] Run installer smoke tests on clean platform images.
- [ ] Verify upgrade, uninstall, file association, and CLI launch behaviour.
- [ ] Sign artifacts with the protected release key.
- [ ] Verify detached signatures from a clean environment.
- [ ] Attach manifest, checksums, signatures, SBOM, and release notes.
- [ ] Confirm licensing notices and third-party attributions are included.
- [ ] Confirm no installer is published unless all required checks pass.

The current workflow uploads build artifacts for inspection but has no publish
job. A release must not be announced merely because these build jobs pass.
