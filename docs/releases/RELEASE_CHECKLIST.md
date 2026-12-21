# OMNIFORM release checklist

This checklist is a release control. The build workflow produces native
installer artifacts; publishing remains
blocked until every required control below is satisfied.

- [ ] Build the Rust CLI and production Qt desktop target (`omniform-desktop`) on
      each supported CI platform.
- [x] Stage versioned binaries and emit a per-platform build manifest.
- [x] Generate and validate `SHA256SUMS` in CI.
- [x] Validate staged artifact names, sizes, and digests.
- [ ] Produce GUI-capable DEB, RPM, AppImage, Flatpak and Arch artifacts on
      qualified Linux runners.
- [ ] Produce GUI-capable MSI and EXE artifacts with pinned Windows packaging tools.
- [ ] Produce GUI-capable DMG and PKG artifacts with a pinned macOS toolchain.
- [x] Run native package structure and installer smoke tests on target runners.
- [ ] Verify upgrade, uninstall, file association, and CLI launch behaviour.
- [ ] Verify GUI launch behaviour for every installer; `omniform-desktop` must
      be present in the installed payload and be the desktop-entry target.
- [x] Sign artifacts with the protected release key in tag/manual release jobs.
- [x] Verify detached signatures before artifact upload.
- [ ] Attach manifest, checksums, signatures, SBOM, and release notes.
- [ ] Confirm licensing notices and third-party attributions are included.
- [x] Confirm no installer is published unless all required checks pass (`publish` needs every target package job).

The release workflow now has a gated publish job, but a release still requires
the protected signing secrets and a real tag/manual execution before it is
evidence-backed.
