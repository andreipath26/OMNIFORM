# Implementation status

This document records the current engineering state. A roadmap phase is not
complete merely because its directory or interface exists; it requires working
code, tests, cross-platform verification, and the acceptance evidence in
`docs/GATES.md`.

## Implemented & Verified

- **P00 Foundation**: Rust workspace (9 members + test crate) all inheriting `license = "Apache-2.0"` from `[workspace.package]`, root `LICENSE`, `deny.toml` policy, CycloneDX SBOM generation, macOS AGL Qt link fix, and cross-platform CI/QA/qualification workflows.
- **P01 Core & CLI (partially verified)**:
  - Magic-byte and extension file inspection (`inspect_file`).
  - Conversion graph (`ConversionGraph`) with `LossProfile` (`Lossless`, `Structural`, `Lossy`) and multi-hop BFS pathfinding + pipeline execution.
  - Persistent `JobStore` with atomic writes (`AtomicOutput`), crash recovery (`recover_interrupted`), `Job::retry`, `omniform jobs retry`, `omniform jobs clear`, and `collision_safe_output` (`convert --auto-rename`).
  - Dependency-free TAR and stored ZIP archive engine (`omniform archive create|list|extract`) with traversal, link, and size-budget defenses.
  - Exact duplicate detector (`omniform duplicates`) by size + SHA-256.
  - CLI commands: `inspect`, `convert`, `batch`, `watch`, `presets`, `dedupe`, `copy`, `edit` (`image resize|crop|rotate|compress|flip|watermark|strip-profile`, `media trim|extract-frame|normalize`, `pdf rotate|extract-pages|redact`), `archive`, `duplicates`, `pdf` (`check|merge|compress|encrypt|decrypt`), `media`, `metadata`, `plugin`, `ai`, `bench`, `font`, `filter-csv`, `hash`, `graph`, `workflow`, `jobs`, `doctor`.
- **P02 Providers & Built-in Transformations**:
  - Built-in dependency-free transformations: JSON formatting/validation, CSV ↔ TSV, CSV → JSONL, Markdown → HTML5, HTML → TXT, line deduplication, SHA-256, 24-bit BMP ↔ binary PPM (P6), and TAR/ZIP archives.
  - Bounded-memory built-ins cover SHA-256, CSV ↔ TSV, CSV → JSONL, JSON lexical formatting, and BMP/PPM conversion. Multi-GB regression evidence remains required; YAML/TOML/XML/Markdown conversions are intentionally separate text-parser paths.
  - Safe, shell-free external provider adapters exist for `ffmpeg`, `libreoffice`, `qpdf`, `imagemagick`, `pandoc`, `exiftool`, OCR/PDF, archive, font, and mesh tools. The P02 fixture suite exercises installed capabilities but skips unavailable optional tools; it is not evidence that the full provider matrix is live-verified.
- **P03 Desktop Shell**:
  - Interactive Qt 6 / QML shell (`desktop/app/Main.qml`) wired to the production `desktop/app/JobController` implementation for conversion, metadata, archive/media/image/PDF editing, persistent history, first-run onboarding, privacy/dependency guidance, plugin compatibility/permission review, workflow v2 saves and migration, settings persistence, and a real system-tray lifecycle. `desktop/spike/` is compatibility-only and compiles the production app sources; it has no duplicate implementation.
- **P04 Platform Boundaries**:
  - Compiled `omniform-platform::integration` install/uninstall API with atomic, managed per-user lifecycle.
  - Linux Nautilus scripts, KDE/Dolphin service menu, XFCE Thunar custom action and autostart registration.
  - Windows per-user Explorer context-menu registry verb and Start-menu ShellLink shortcut.
  - Windows PowerShell-backed native toast notification helper and macOS `osascript` notification helper.
  - macOS per-user Finder Quick Action workflow with Services/Launch Services refresh.
  - Platform-gated Rust tests, Python source contracts, and existing shell/PowerShell integration tests.
- **P05–P06 Editors & Workflows**:
  - `omniform-editors`: safe editor planning, permanent redaction confirmation/flattening contracts, and atomic copy (`omniform copy`).
  - `omniform-workflows`: workflow DAG validation, cycle detection, conditional execution, cancellation, JSON round-trip, and permissioned plugin manifests (`omniform workflow`, `omniform plugin validate`).
- **P07 Local AI (partial)**:
  - `omniform-local-ai`: offline-only model manifest validation, resource budget enforcement, traversal-safe artifact paths, runtime discovery, and fail-closed ONNX Runtime, whisper.cpp and llama.cpp subprocess adapters. Task-specific model pipelines, fixtures and full desktop integration remain outstanding.
- **P08–P09 Security, Benchmarks, QA & Packaging**:
  - `omniform-security`: portable path containment, archive symlink/hardlink rejection, command allowlist, resource budgets, private temp dir creation, and secret redaction.
  - Micro-benchmark command (`omniform bench`), Python smoke suite (`scripts/smoke_test.py`), `.deb` packaging (`packaging/scripts/build_deb.sh`), and release manifest validator (`packaging/scripts/validate_release.py`).

## Remaining for v1.0 Production

- Multi-GB memory regression evidence for all advertised P01 built-ins; live runner evidence for the complete P02 matrix, including RAR, PDF OCR/forms/PDF-A, and 3D mesh conversion.
- Clean Windows/macOS runner execution and native-host evidence for the compiled platform adapters; visual workflow DAG editing and video preview remain incomplete, while the contextual radial menu and multi-page document/PDF preview are implemented in code and still need native/real-file evidence.
- P06 workflow services are implemented: versioned schedule migration/due tracking, persistent recursive watches, loopback worker IPC, plugin lifecycle/permission approvals, and a fail-closed `wasmtime` runtime adapter. `wasmtime` remains an explicit target-host capability rather than a vendored dependency.
- GUI-capable OS installer builders now include the desktop executable and its
  runtime strategy for DEB/RPM/AppImage/Flatpak/Arch/MSI/EXE/DMG/PKG. The
  remaining release work is evidence, not the launcher contract: successful
  target-host builds, clean-target install/upgrade/uninstall, protected-key
  signing, and an actual version-tag publication are still required.
