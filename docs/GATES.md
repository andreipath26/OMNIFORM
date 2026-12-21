# Acceptance gates

| Gate | Status | Evidence / Notes |
|---|---|---|
| G00 (Foundation & Licensing) | READY FOR CI | Workspace builds, `deny.toml` fixed, `docs/LICENSING.md` updated to Apache-2.0, macOS AGL Qt link fix applied. Pending final CI run. |
| G01 (Core Engine & CLI) | PRE-PROD VERIFIED | `inspect`, `convert`, `hash`, `graph`, `jobs`, `doctor`, `AtomicOutput`, and `JobStore` recovery implemented and unit-tested. |
| G02 (Providers & Formats) | PARTIAL (BUILTIN VERIFIED) | Built-in data/BMP/PPM conversions verified end-to-end; `ffmpeg`/`libreoffice`/`qpdf` adapters unit-tested with fake runner, pending live binary fixtures. |
| G03 (Desktop Radial UI) | PRE-PROD VERIFIED (SPIKE) | Qt 6/QML radial shell + `JobController` wired to `omniform inspect`; unavailable operations explicitly disabled. Pending `qt` CI pass. |
| G04 (Platform Integrations) | SCAFFOLDING | `omniform-platform` capability reporting tested; OS integration scripts present as fallbacks. |
| G05 (Editors) | CONTRACTS VERIFIED | `omniform-editors` contracts & atomic copy tested; full media/PDF editor backends pending. |
| G06 (Workflows & Plugins) | PRE-PROD VERIFIED | `omniform-workflows` DAG/condition/cancellation/JSON/manifest tests + `omniform workflow` CLI execution verified. |
| G07 (Local AI) | CONTRACTS VERIFIED | Offline-only manifests, resource bounds, and graceful unavailable adapters tested; inference runtime pending. |
| G08 (Security & Benchmarks) | PRE-PROD VERIFIED | `omniform-security` policy tests and Python archive/path safety smoke suite passing. |
| G09 (Packaging & Release) | TEMPLATES VERIFIED | `validate_release.py` passes on templates/manifest; real OS installer generation pending release tag. |

Every gate requires commit-specific evidence: implementation, tests, real output verification, platform compatibility, documentation, license review and CI results. No placeholder functionality or simulated signoff.
