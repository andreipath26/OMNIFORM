# Implementation status

This document records the current engineering state. A roadmap phase is not
complete merely because its directory or interface exists; it requires working
code, tests, cross-platform verification, and the acceptance evidence in
`docs/GATES.md`.

## Implemented & Verified

- **P00 Foundation**: Rust workspace (9 members), `Apache-2.0` workspace licensing boundaries, `deny.toml` policy, CycloneDX SBOM generation, macOS AGL Qt link fix, and cross-platform CI/QA/qualification workflows.
- **P01 Core & CLI**:
  - Magic-byte and extension file inspection (`inspect_file`).
  - Conversion graph (`ConversionGraph`) with `LossProfile` (`Lossless`, `Structural`, `Lossy`) and multi-hop BFS pathfinding + pipeline execution.
  - Persistent `JobStore` with atomic writes (`AtomicOutput`) and crash recovery (`recover_interrupted`).
  - Dependency-free TAR and stored ZIP archive engine (`omniform archive create|list|extract`) with traversal, link, and size-budget defenses.
  - Exact duplicate detector (`omniform duplicates`) by size + SHA-256.
  - CLI commands: `inspect`, `convert`, `batch`, `dedupe`, `copy`, `archive`, `duplicates`, `pdf`, `media`, `metadata`, `plugin`, `ai`, `bench`, `hash`, `graph`, `workflow`, `jobs`, `doctor`.
- **P02 Providers & Built-in Transformations**:
  - Built-in dependency-free transformations: JSON formatting/validation, CSV ↔ TSV, CSV → JSONL, Markdown → HTML5, HTML → TXT, line deduplication, SHA-256, 24-bit BMP ↔ binary PPM (P6), and TAR/ZIP archives.
  - Safe, shell-free external provider adapters (`ffmpeg`, `libreoffice`, `qpdf`, `imagemagick`, `pandoc`, `exiftool`) with capability discovery.
- **P03 Desktop Shell**:
  - Interactive Qt 6 / QML radial-menu shell (`desktop/spike/Main.qml`) wired to `JobController` (`JobController.h` / `JobController.cpp`) for `Convert` (with dynamic `ConversionGraph` target pills), `Metadata` (`inspect`), `Compress` (`archive create`), `Extract` (`archive extract`), and `Cancel`.
- **P04 Platform Boundaries**:
  - `omniform-platform` crate reporting host capabilities and fallback posture for Linux, Windows, and macOS, plus integration scripts under `integrations/`.
- **P05–P07 Editors, Workflows & Local AI**:
  - `omniform-editors`: safe editor planning, permanent redaction confirmation/flattening contracts, and atomic copy (`omniform copy`).
  - `omniform-workflows`: workflow DAG validation, cycle detection, conditional execution, cancellation, JSON round-trip, and permissioned plugin manifests (`omniform workflow`, `omniform plugin validate`).
  - `omniform-local-ai`: offline-only model manifest validation, resource budget enforcement, traversal-safe artifact paths, and `omniform ai check`.
- **P08–P09 Security, Benchmarks, QA & Packaging**:
  - `omniform-security`: portable path containment, archive symlink/hardlink rejection, command allowlist, resource budgets, private temp dir creation, and secret redaction.
  - Micro-benchmark command (`omniform bench`), Python smoke suite (`scripts/smoke_test.py`), and release manifest validator (`packaging/scripts/validate_release.py`).

## Remaining for v1.0 Production

- External provider conversions (`ffmpeg`, `libreoffice`, `qpdf`, `imagemagick`, `pandoc`, `exiftool`) require those binaries on the host `PATH` and fixture-backed execution tests on CI runners that install them.
- Native OS file-manager extensions (Nautilus/Dolphin/Explorer/Finder) are currently fallback scripts rather than compiled native shell extensions.
- Local AI inference runtimes (ONNX Runtime / whisper.cpp) and pixel/PDF editor backends are contract-only until concrete runtimes are integrated.
- Signed OS installer artifacts (DEB/AppImage/MSI/DMG) are generated on release tags.
