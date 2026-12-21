# Implementation status

This document records the current engineering state. A roadmap phase is not
complete merely because its directory or interface exists; it requires working
code, tests, cross-platform verification, and the acceptance evidence in
`docs/GATES.md`.

## Implemented & Verified

- **P00 Foundation**: Rust workspace (9 members + test crate) all inheriting `license = "Apache-2.0"` from `[workspace.package]`, root `LICENSE`, `deny.toml` policy, CycloneDX SBOM generation, macOS AGL Qt link fix, and cross-platform CI/QA/qualification workflows.
- **P01 Core & CLI**:
  - Magic-byte and extension file inspection (`inspect_file`).
  - Conversion graph (`ConversionGraph`) with `LossProfile` (`Lossless`, `Structural`, `Lossy`) and multi-hop BFS pathfinding + pipeline execution.
  - Persistent `JobStore` with atomic writes (`AtomicOutput`), crash recovery (`recover_interrupted`), `Job::retry`, `omniform jobs retry`, `omniform jobs clear`, and `collision_safe_output` (`convert --auto-rename`).
  - Dependency-free TAR and stored ZIP archive engine (`omniform archive create|list|extract`) with traversal, link, and size-budget defenses.
  - Exact duplicate detector (`omniform duplicates`) by size + SHA-256.
  - CLI commands: `inspect`, `convert`, `batch`, `watch`, `presets`, `dedupe`, `copy`, `edit` (`image resize|crop|rotate|compress|flip|watermark|strip-profile`, `media trim|extract-frame|normalize`, `pdf rotate|extract-pages|redact`), `archive`, `duplicates`, `pdf` (`check|merge|compress|encrypt|decrypt`), `media`, `metadata`, `plugin`, `ai`, `bench`, `font`, `filter-csv`, `hash`, `graph`, `workflow`, `jobs`, `doctor`.
- **P02 Providers & Built-in Transformations**:
  - Built-in dependency-free transformations: JSON formatting/validation, CSV ↔ TSV, CSV → JSONL, Markdown → HTML5, HTML → TXT, line deduplication, SHA-256, 24-bit BMP ↔ binary PPM (P6), and TAR/ZIP archives.
  - Safe, shell-free external provider adapters (`ffmpeg`, `libreoffice`, `qpdf`, `imagemagick`, `pandoc`, `exiftool`) with capability discovery and live fixture tests for `ffmpeg`, `qpdf`, `imagemagick`, `pandoc`, and `exiftool`.
- **P03 Desktop Shell**:
  - Interactive Qt 6 / QML radial-menu shell (`desktop/spike/Main.qml`) wired to `JobController` (`JobController.h` / `JobController.cpp`) for `Convert` (with dynamic `ConversionGraph` target pills), `Metadata`, `Compress`, `Extract`, `Resize`, `Crop`, `Merge`, `Redact`, `Cancel`, `Retry`, `Auto-rename` toggle, and `Providers` (`doctor`) probe.
- **P04 Platform Boundaries**:
  - `omniform-platform` crate reporting host capabilities and fallback posture for Linux, Windows, and macOS, plus integration scripts under `integrations/` tested in sandboxed `HOME`/`XDG_DATA_HOME`.
- **P05–P07 Editors, Workflows & Local AI**:
  - `omniform-editors`: safe editor planning, permanent redaction confirmation/flattening contracts, and atomic copy (`omniform copy`).
  - `omniform-workflows`: workflow DAG validation, cycle detection, conditional execution, cancellation, JSON round-trip, and permissioned plugin manifests (`omniform workflow`, `omniform plugin validate`).
  - `omniform-local-ai`: offline-only model manifest validation, resource budget enforcement, traversal-safe artifact paths, and `omniform ai check`.
- **P08–P09 Security, Benchmarks, QA & Packaging**:
  - `omniform-security`: portable path containment, archive symlink/hardlink rejection, command allowlist, resource budgets, private temp dir creation, and secret redaction.
  - Micro-benchmark command (`omniform bench`), Python smoke suite (`scripts/smoke_test.py`), `.deb` packaging (`packaging/scripts/build_deb.sh`), and release manifest validator (`packaging/scripts/validate_release.py`).

## Remaining for v1.0 Production

- Live `libreoffice` CI runner tests, 7z/rar/zstd extractors, PDF OCR/forms/PDF-A, and 3D mesh converters.
- Compiled native OS file-manager extensions (Nautilus/Dolphin/Explorer/Finder), tray icon, visual workflow DAG editor, and multi-page PDF/video previewer.
- WASM sandboxed plugin runtime and Local AI inference runtimes (ONNX Runtime / `whisper.cpp`).
- Signed OS installer artifacts (RPM/AppImage/Flatpak/MSI/DMG/PKG) on clean target OS environments.
