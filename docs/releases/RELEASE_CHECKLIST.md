# OMNIFORM release checklist

This checklist is a release control. The build workflow produces native
installer artifacts; publishing remains
blocked until every required control below is satisfied.

- [ ] Build the Rust CLI and production Qt desktop target (`omniform-desktop`) on
      each supported CI platform.
- [ ] Stage versioned binaries and emit a per-platform build manifest.
- [ ] Generate and validate `SHA256SUMS` in CI.
- [ ] Validate staged artifact names, sizes, and digests.
- [ ] Produce GUI-capable DEB, RPM, AppImage, Flatpak and Arch artifacts on
      qualified Linux runners.
- [ ] Produce GUI-capable MSI and EXE artifacts with pinned Windows packaging tools.
- [ ] Produce GUI-capable DMG and PKG artifacts with a pinned macOS toolchain.
- [ ] Run native package structure and installer smoke tests on target runners.
- [ ] Verify upgrade, uninstall, file association, and CLI launch behaviour.
- [ ] Verify GUI launch behaviour for every installer; `omniform-desktop` must
      be present in the installed payload and be the desktop-entry target.
- [ ] Sign artifacts with the protected release key in tag/manual release jobs.
- [ ] Verify detached signatures before artifact upload, with one signature required per artifact.
- [ ] Attach manifest, checksums, signatures, SBOM, and release notes.
- [ ] Confirm licensing notices and third-party attributions are included.
- [ ] Confirm no installer is published unless all required checks pass (`publish` needs every target package job).

The release workflow is fail-closed. A real tag/manual execution is still
required to obtain external evidence because signing secrets, native runners,
and package-manager installation are not available in a normal development
checkout.

The unchecked items above are evidence gates, not missing workflow logic: the
workflow now contains the build, payload, lifecycle, signing, SBOM, and publish
checks, but they cannot be truthfully marked complete until a real release run
produces the artifacts and passes on the target hosts.

Each package job now emits `build-manifest.json`, validates every listed digest,
requires a detached signature for every non-metadata artifact, and runs its
platform-specific payload and install lifecycle checks. The SBOM job emits and
validates `omniform.cdx.json` from locked Cargo metadata.
