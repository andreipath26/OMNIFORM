# OMNIFORM release checklist

This checklist is intentionally not a release claim. It records work required
before publishing installers.

- [ ] Build and test a tagged source revision on each supported platform.
- [ ] Produce DEB and AppImage artifacts on qualified Linux runners.
- [ ] Produce MSI artifact with a pinned WiX toolchain.
- [ ] Produce DMG artifact with a pinned macOS toolchain.
- [ ] Run installer smoke tests on clean platform images.
- [ ] Verify upgrade, uninstall, file association, and CLI launch behaviour.
- [ ] Generate and verify `SHA256SUMS`.
- [ ] Sign artifacts with the protected release key.
- [ ] Verify detached signatures from a clean environment.
- [ ] Attach manifest, checksums, signatures, SBOM, and release notes.
- [ ] Confirm licensing notices and third-party attributions are included.
- [ ] Confirm no installer is published unless all required checks pass.
