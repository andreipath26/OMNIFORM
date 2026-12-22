# P01âP09 completion matrix

This matrix is the authoritative work queue. A row is complete only when its
implementation, automated test, target-host evidence, and documentation are
all present. âCapability-gatedâ means the product fails closed when a
dependency is absent; it does not mean the capability has been live-verified.

| Phase | Requirement | Implementation | Evidence required | Status |
|---|---|---|---|---|
| P01 | Streaming/bounded-memory built-in CSV/JSON/image transforms | `crates/core/src/data.rs`, `crates/cli/src/main.rs`, `benchmarks/streaming_memory.py` | Multi-GB memory regression tests | Partial; 1 GiB CSVâTSV RSS regression is wired into CI. Multi-GB coverage for all advertised CSV/JSON/image built-ins remains pending |
| P01 | Interrupted subprocess recovery | `JobStore`, cancellable runner | CI integration test | Implemented; CI evidence pending |
| P02 | Live image matrix | provider adapters and `tests/live_p02.rs` | Strict runner with ImageMagick and librsvg | Implemented; strict CI qualification wired |
| P02 | Audio/video merge, loudness, hardware encoding | FFmpeg adapters | Live FFmpeg fixtures and explicit encoder probe | Implemented for software/explicit encoder selection; hardware acceleration remains host-specific and is explicitly not inferred |
| P02 | PDF OCR, annotations, forms, PDF/A | OCRmyPDF, qpdf, pdftk, veraPDF adapters/CLI | Strict PDF runner; live AcroForm fixture and veraPDF host capability | OCR/cleaning is strict-CI qualified; forms need a redistributable AcroForm fixture and veraPDF is explicitly host-gated |
| P02 | Office, EPUB, LaTeX | LibreOffice/pandoc adapters | Live conversion fixtures on the supported runner | Implemented; strict CI qualification wired |
| P02 | GZIP/BZIP2/XZ/Zstd/7Z/RAR | TAR codecs, 7Z/RAR safe extraction | Safe extraction fixtures | Implemented for supported codecs/7Z; RAR creation is explicitly unqualified because no redistributable creator is available |
| P02 | Fonts and 3D/scientific formats | FontForge/fontTools/Assimp adapters | Conversion or inspection matrix | Implemented; strict CI qualification wired |
| P03 | Production desktop structure | `desktop/app` and CMake target | Native Qt build on 3 OSes | Desktop shell and keyboard-accessible contextual radial menu implemented; native Qt, visual qualification, and cross-platform evidence remain pending |
| P03 | Queue/history/dashboard/settings/workflow/plugin pages | QML pages and controller | Behavioral QML tests | Implemented; native QML-runner evidence pending |
| P03 | First-run onboarding, privacy/dependency guidance, tray lifecycle | `desktop/app` | QML/controller contracts and native Qt smoke | Implemented; native runner evidence pending |
| P03 | Real previews, tray, themes, DPI, multi-monitor | Desktop shell | Native UI/CTest evidence | Implemented in code; host/golden evidence pending |
| P04 | Linux native integrations | `platform/src/linux.rs` | Clean Linux install/uninstall | Implemented; clean-VM evidence pending |
| P04 | Windows native integrations | `platform/src/windows.rs` | Clean Windows install/uninstall | Implemented; runner evidence pending |
| P04 | macOS native integrations | `platform/src/macos.rs` | Clean macOS install/uninstall | Implemented; runner evidence pending |
| P05 | Interactive image/media/PDF editors | `crates/editors`, desktop QML | Real-file editor tests | Implemented; native/real-file evidence pending |
| P05 | Color management, metadata, redaction, archive editing | providers/editor APIs | Round-trip fixtures | Implemented; provider-dependent round-trip evidence pending |
| P06 | Visual workflow DAG and schema migration | workflows + desktop | Migration and end-to-end execution tests | Implemented in code / evidence pending; desktop writes v2 and exposes legacy migration, but the visual DAG and end-to-end runner evidence remain incomplete |
| P06 | Watches, schedules, desktop-worker IPC | workflow service modules | Restart and end-to-end tests | Implemented; target evidence pending |
| P06 | Plugin lifecycle and sandboxed WASM | plugin store + wasmtime adapter | Real WASM fixture and permission tests | Implemented; `wasmtime` host evidence pending |
| P07 | Catalog, validator, keyring, consent, artifact verification | `crates/local-ai` | Contract tests | Implemented contracts; feature integration pending |
| P07 | ONNX/whisper.cpp/llama.cpp inference | `crates/local-ai/src/runtimes.rs`, `crates/local-ai/src/lib.rs` | Real model inference fixtures | Partial; concrete offline transcription and action-planning pipelines exist, while ONNX task pipelines and real model fixtures remain pending |
| P08 | Fuzz harness | `fuzz/` and CI | Sustained corpus/fuzz artifacts | Partial; bounded smoke exists, sustained corpus qualification pending |
| P08 | SIMD and reference telemetry | core/benchmarks | Reference hardware results and thresholds | Benchmark/evidence controls implemented; reference hardware pending |
| P09 | Native installers | `packaging/` and release workflow | Build/smoke tests for every format | GUI-capable builders implemented; target artifacts pending |
| P09 | Signing and publication | release workflow | Signed tag release with manifest/SBOM | Partial; protected-key/tag evidence pending |

## Execution order

1. Close P01 memory guarantees and recovery evidence.
2. Close P02 provider wiring and live format matrix.
3. Keep `desktop/spike` as a compatibility-only target that reuses `desktop/app`; all production controls live in one implementation.
4. Close P05 editor behavior and round-trip tests.
5. Close P06 end-to-end workflows/plugins.
6. Close P07 real-runtime execution tests.
7. Close P04 native host and clean-environment evidence.
8. Close P08 fuzz/benchmark thresholds.
9. Close P09 signed package/release evidence.
10. Re-run every gate and update this matrix only from generated evidence.
