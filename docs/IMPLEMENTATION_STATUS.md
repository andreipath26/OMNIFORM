# Implementation status

This document records the current engineering state. A roadmap phase is not
complete merely because its directory or interface exists; it requires working
code, tests, cross-platform verification, and the acceptance evidence in
`docs/GATES.md`.

## Completed in the current implementation branch

- Rust workspace and cross-platform CI foundation.
- Core file inspection using bounded magic-byte and extension detection.
- Job lifecycle primitives and collision-safe atomic output staging.
- CLI `inspect` and `doctor` commands.
- Safe, shell-free external provider contracts for FFmpeg, LibreOffice, and QPDF.
- Interactive Qt/QML radial-menu prototype with file drop and operation feedback.
- Platform capability reports and documented Linux, Windows, and macOS fallbacks.
- Portable archive/path safety tests and repository smoke workflow.

## Not yet release-complete

- The provider adapters do not yet implement the full conversion matrix.
- Native file-manager integration is still fallback scaffolding.
- The editor, workflow, plugin, local-AI, performance, and packaging workstreams
  require their own implementation and acceptance tests.
- Installer artifacts have not been generated or tested on real operating
  systems.
- CI must pass on the final integrated commit before any release claim.

## Release rule

OMNIFORM is not production-ready until all mandatory gates are closed with
commit-specific evidence. A passing build alone does not close a usability,
security, or platform-integration gate.
