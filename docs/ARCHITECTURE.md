# Architecture

Status: validated (P00).

Rust shared core, independent of UI and OS. Qt 6/QML (`desktop/app`) is the production desktop shell, communicating with the `omniform` CLI/core via structured `QProcess` argument arrays (no shell interpolation). `desktop/spike` is a compatibility-only CMake boundary that compiles the production app sources and contains no alternate UI. Native integration adapters for Linux, Windows, and macOS expose capability discovery; unsupported gestures use explicit fallbacks. Wayland global drag/modifier interception is not assumed.

The desktop shell owns first-run onboarding, local privacy disclosure, optional-provider guidance, persistent settings/history, plugin review, and workflow migration actions. Settings are stored through `QSettings`; workflow documents are written as schema v2 and legacy documents are migrated through the core command.

Layers: platform adapters -> radial UI / dashboard / CLI -> application services -> processing core -> isolated providers -> local storage.

Provider contracts declare format pairs, operations, loss characteristics (`Lossless`, `Structural`, `Lossy`), dependency versions, permissions, resource needs, and cancellation. Capabilities are discovered dynamically (`omniform doctor`) rather than advertising unavailable codecs. Structured argument arrays are used exclusively—never shell interpolation. Jobs write temporary outputs via `AtomicOutput`, validate, and atomically publish without overwriting inputs by default. Job state is persisted via `JobStore`, distinguishing cancellation from failure and recovering interrupted jobs. Network is disabled by default. Plugins are versioned and permissioned (`PluginManifest`). Local AI models are separately installed and strictly offline (`OfflinePolicy::RequireLocalArtifact`).

External provider boundaries: FFmpeg, LibreOffice, QPDF, ImageMagick, Pandoc, and ExifTool (each documented in `docs/LICENSING.md` with version-specific licensing and redistribution boundaries).
