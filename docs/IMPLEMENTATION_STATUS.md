# Implementation status

This document records the current engineering state. A roadmap phase is not
complete merely because its directory or interface exists; it requires working
code, tests, cross-platform verification, and the acceptance evidence in
`docs/GATES.md`.

## Completed in `implementation/p01-p09`

- **P00 Foundation**: Rust workspace (9 members including `platform` and `tests/local_ai`), Apache-2.0 workspace licensing documentation, `deny.toml` policy (with `allow-wildcard-paths = true` and versioned path dependencies), macOS AGL link fix in `desktop/spike/CMakeLists.txt`, and cross-platform CI/QA/qualification workflows.
- **P01 Core & CLI**:
  - Bounded magic-byte and extension file inspection (`inspect_file`).
  - Conversion graph (`ConversionGraph`) with explicit `LossProfile` (`Lossless`, `Structural`, `Lossy`) and multi-hop BFS pathfinding.
  - Persistent `JobStore` with atomic writes (`AtomicOutput`) and crash recovery (`recover_interrupted`).
  - CLI commands: `inspect`, `convert`, `hash`, `graph`, `workflow`, `jobs`, `doctor` (probing builtin and external providers plus host platform capabilities).
- **P02 Providers & Built-in Transformations**:
  - Built-in dependency-free transformations: JSON validation/formatting, CSV <-> TSV, CSV -> JSONL, line deduplication, SHA-256, and 24-bit BMP <-> binary PPM (P6) pixel conversion.
  - Safe, shell-free external provider adapters (`ffmpeg`, `libreoffice`, `qpdf`) with structured argument arrays and capability discovery.
- **P03 Desktop Shell**:
  - Interactive Qt 6 / QML radial-menu shell (`desktop/spike/Main.qml`) wired to `JobController` (`JobController.h` / `JobController.cpp`) via `QProcess`, accurately disabling unregistered operations and executing `inspect` locally.
- **P04 Platform Boundaries**:
  - `omniform-platform` crate reporting host capabilities and fallback posture for Linux, Windows, and macOS, plus integration scripts under `integrations/`.
- **P05–P07 Contracts & Engines**:
  - `omniform-editors`: safe editor planning, permanent redaction confirmation/flattening contracts, and atomic copy.
  - `omniform-workflows`: dependency-free workflow DAG validation, cycle detection, conditional execution, cancellation, JSON round-trip, and permissioned plugin manifests.
  - `omniform-local-ai`: offline-only model manifest validation, resource budget enforcement, traversal-safe artifact paths, and graceful unavailable adapters.
- **P08–P09 Security, QA & Packaging**:
  - `omniform-security`: portable relative-path containment, archive symlink/hardlink rejection, command allowlist, resource budgets, private temp dir creation, and secret redaction.
  - Python smoke suite (`scripts/smoke_test.py`) covering archive/path safety, security contracts, and workflow/plugin fixtures.
  - Release manifest validator (`packaging/scripts/validate_release.py`) and packaging templates (`deb`, `appimage`, `macos`, `windows`).

## Remaining before v1.0 Production

- External provider conversions (`ffmpeg`, `libreoffice`, `qpdf`) require those binaries on the host `PATH` and fixture-backed execution tests on CI runners that install them.
- Native OS file-manager extensions (Nautilus/Dolphin/Explorer/Finder) are currently fallback scripts rather than compiled native shell extensions.
- Local AI inference runtimes (ONNX Runtime / whisper.cpp) and media/PDF editor backends are contract-only until concrete runtimes are integrated.
- Final GitHub Actions CI run (`ci.yml`, `qualification.yml`, `qa.yml`) must pass across `ubuntu-latest`, `windows-latest`, and `macos-latest` before tagging a release.
