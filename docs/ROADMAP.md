# OMNIFORM roadmap v1.0

Every format. One application.

Build an independent offline-first desktop file transformation platform for Linux, Windows and macOS, x86-64 and ARM64 where supported. No mandatory account, network or AI. Non-destructive by default; all GUI operations available via CLI.

| Phase | Deliverables | Acceptance gate |
|---|---|---|
| P00 | Research, architecture, workspace, CI, licensing, SBOM and engineering policy | G00: builds on all platforms; licensing and architecture reviewed |
| P01 | MIME/signature detection, conversion graph with loss awareness, job queue, cancellation, recovery, atomic outputs, hardware/dependency detection, CLI | G01: real jobs execute, cancel, recover and validate |
| P02 | Images, video, audio, PDF, office documents, archives, structured data, optional fonts, ebooks, 3D and scientific formats | G02: every advertised conversion tested with fixtures |
| P03 | Contextual radial menu, nested formats, previews, keyboard/accessibility, dashboard, tray, history and settings | G03: every visible control wired |
| P04 | GNOME/KDE/XFCE and file managers, X11/Wayland, Windows Explorer, macOS Finder, shortcuts, notifications, fallback context menus | G04: actual OS installation and interaction tests |
| P05 | Image, video, audio, PDF, metadata, data, archive and batch editors; preview and undo | G05: verified outputs, permanent redaction tests |
| P06 | Workflow DAGs, folder watches, schedules, conditional execution, presets, import/export, versioned permissioned plugins, CLI/IPC | G06: reliable workflows and plugin lifecycle |
| P07 | Optional local background removal, restoration, upscaling, transcription, OCR/layout, tagging, semantic search, NER and natural-language workflows | G07: offline, bounded resources, graceful failure |
| P08 | Streaming, SIMD, adaptive concurrency, hardware acceleration, sandboxing, privacy, malformed inputs, signed updates | G08: benchmark and security qualification |
| P09 | Unit/integration/fuzz/UI/golden tests, DEB/RPM/AppImage/Flatpak/Arch/MSI/EXE/DMG/PKG, signing, uninstall, docs | G09: verified installers and no release blockers |

## Provider scope
- Images: JPEG PNG GIF BMP TIFF WebP AVIF HEIF JPEG XL RAW PSD EXR SVG ICO ICNS; conversion, resize, crop, rotate, compress, watermark and color profiles.
- Multimedia: FFmpeg for codecs, remux, trim, merge, subtitles, audio/frame extraction, normalization and hardware acceleration.
- PDF: merge/split/reorder/rotate, extract, OCR, compress, annotate, permanent redact, encrypt/decrypt with authorization, forms, PDF/A validation.
- Office: DOC/DOCX/ODT/RTF/TXT, XLS/XLSX/ODS/CSV, PPT/PPTX/ODP, HTML/Markdown/EPUB/LaTeX; LibreOffice and Pandoc candidates.
- Archives: ZIP TAR GZIP BZIP2 XZ Zstd 7Z and supported RAR extraction; traversal and bomb defenses.
- Data: JSON YAML TOML XML CSV TSV JSONL; validation, formatting, filtering and deduplication.
- Metadata: EXIF XMP IPTC and multimedia tags; inspect, edit, remove.
- Files: batch rename, checksums, duplicate detection; destructive operations explicitly confirmed.

## Milestones
v0.1 engine; v0.2 converter; v0.3 desktop; v0.4 cross-platform; v0.5 editors; v0.6 automation; v0.7 local AI; v0.9 release candidate; v1.0 production.

## Targets (not measured)
Idle CPU <1%, background RAM <100 MB excluding providers, warm radial menu <100 ms, cold startup <2 s on defined reference hardware. Bounded memory for large files where supported.

Gate state is maintained in `docs/GATES.md`; G00 is currently closed
pre-production and the remaining gates are open or evidence-pending. No
mockups, dead controls, fabricated verification or unsupported capability
claims are acceptable.
## Desktop UX closure

The production desktop shell now owns first-run onboarding, privacy disclosure,
optional dependency guidance, plugin discovery/install/upgrade/removal with API
and permission review, settings/history persistence, workflow schema migration,
and the system-tray lifecycle. `desktop/spike` is retained only as a compatibility
target and reuses `desktop/app` sources, so desktop behavior has one production
implementation.
