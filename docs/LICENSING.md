# Licensing review

Workspace license: `Apache-2.0` (zero third-party Rust crate dependencies in the core workspace; enforced via `deny.toml` and `cargo-cyclonedx` SBOM generation).

## External provider and runtime boundaries

External tools are invoked as separate processes via structured argument arrays (never statically or dynamically linked into the Rust core):

| Component | Expected SPDX / License | Boundary & Redistribution Notes |
|---|---|---|
| Rust workspace (`crates/*`) | `Apache-2.0` | Self-contained, zero external crate dependencies |
| Qt 6 / QML (`desktop/spike`) | `LGPL-3.0-only` (or commercial) | Dynamic linkage; preserve LGPL relinking & notices |
| FFmpeg / ffprobe | `LGPL-2.1-or-later` or `GPL-2.0-or-later` (build-dependent) | External process only; do not bundle GPL builds in non-GPL distributions |
| LibreOffice | `MPL-2.0` | External headless process only |
| QPDF | `Apache-2.0` | External process only |
| Pandoc | `GPL-2.0-or-later` | External process only (optional user-installed provider) |
| ExifTool | `Artistic-1.0-Perl` OR `GPL-1.0-or-later` | External process only (optional user-installed provider) |
| Local AI weights (ONNX/GGUF) | Model-specific | Separately installed by user; never bundled in core binaries |

Public visibility does not grant permission to reuse third-party code. Any future Rust crate dependency must pass `deny.toml` (`MIT`, `Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Unicode-3.0`, `Zlib`) and be recorded in the CycloneDX SBOM.
