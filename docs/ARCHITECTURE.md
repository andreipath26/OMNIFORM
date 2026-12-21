# Architecture

Status: validated (P00).

Rust shared core, independent of UI and OS. Qt 6/QML (`desktop/spike`) is the desktop shell, communicating with the `omniform` CLI/core via structured `QProcess` argument arrays (no shell interpolation). Native integration adapters for Linux, Windows, and macOS expose capability discovery; unsupported gestures use explicit fallbacks. Wayland global drag/modifier interception is not assumed.

Layers: platform adapters -> radial UI / dashboard / CLI -> application services -> processing core -> isolated providers -> local storage.

Provider contracts declare format pairs, operations, loss characteristics (`Lossless`, `Structural`, `Lossy`), dependency versions, permissions, resource needs, and cancellation. Capabilities are discovered dynamically (`omniform doctor`) rather than advertising unavailable codecs. Structured argument arrays are used exclusively—never shell interpolation. Jobs write temporary outputs via `AtomicOutput`, validate, and atomically publish without overwriting inputs by default. Job state is persisted via `JobStore`, distinguishing cancellation from failure and recovering interrupted jobs. Network is disabled by default. Plugins are versioned and permissioned (`PluginManifest`). Local AI models are separately installed and strictly offline (`OfflinePolicy::RequireLocalArtifact`).

External provider boundaries: FFmpeg, LibreOffice, QPDF, ImageMagick, Pandoc, and ExifTool (each documented in `docs/LICENSING.md` with version-specific licensing and redistribution boundaries).
