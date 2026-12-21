# Architecture

Status: proposed, pending P00 validation.

Rust shared core, independent of UI and OS. Qt 6/QML is a candidate, not an approved dependency. Native integration adapters for Linux, Windows and macOS expose capability discovery; unsupported gestures must have explicit fallback. Wayland global drag/modifier interception is not assumed.

Layers: platform adapters -> radial UI/dashboard/CLI -> application services -> processing core -> isolated providers -> local storage.

Provider contracts must declare format pairs, operations, loss characteristics, dependency versions, permissions, resource needs and cancellation. Detect actual capability rather than advertise unavailable codecs. Use structured argument arrays, never shell interpolation. Jobs write temporary outputs then validate and atomically publish; never overwrite inputs by default. Persist job state, distinguish cancellation from failure, clean temporary files. SQLite candidate for history/configuration. Network disabled by default where feasible. Plugins versioned and permissioned; evaluate WASM isolation. Local AI models separately installed.

Candidates: FFmpeg, libvips, ImageMagick, LibRaw, resvg, QPDF, PDFium, Tesseract, LibreOffice, Pandoc, ExifTool, libarchive, ONNX Runtime, whisper.cpp. Each requires version-specific licensing, redistribution and security review. No clone code copied without approval.

Planned directories: crates/core, formats, jobs, providers, plugins, automation, storage, security, local-ai, cli; desktop/ui, radial-menu, editors, assets; platform/linux, windows, macos; integrations, packaging, benchmarks, tests, fixtures, docs, scripts.
