# Provider Capability Matrix

All external providers are invoked as isolated child processes via structured argument arrays (never shell interpolation). Missing providers are reported truthfully by `omniform doctor`.

| Provider | Binary (`PATH`) | Version Probe Flag | Adapter/CLI Operations | License Boundary |
|---|---|---|---|---|
| `builtin-data` | Built-in | N/A | JSON, YAML, TOML, XML, CSV, TSV, JSONL, MD, HTML, TXT, `dedupe`, `filter-csv`, SHA-256; bounded streaming is currently implemented only for CSV â TSV and CSV â JSONL (plus SHA-256) | `Apache-2.0` |
| `builtin-image` | Built-in | N/A | 24-bit `bmp <-> ppm` | `Apache-2.0` |
| `builtin-archive` | Built-in | N/A | POSIX ustar `.tar` (`create`, `list`, `extract`, `add`, `remove`) & stored `.zip` (`create`, `list`, `extract`) plus safe-validator handoff for gzip/bzip2/xz/zstd streams | `Apache-2.0` |
| `ffmpeg` | `ffmpeg` / `ffprobe` | `-version` | Transcode, concat merge, audio extraction, frame extraction, probe, trim, crop, rotate, subtitles, measured loudness normalization, explicit hardware encoder selection | `LGPL-2.1+` / `GPL-2.0+` (external) |
| `qpdf` | `qpdf` | `--version` | PDF `check`, `merge`, `split`, `reorder`, `rotate`, `extract-pages`, `compress`, `encrypt`, `decrypt` | `Apache-2.0` (external) |
| `imagemagick` | `magick` or `convert` | `--version` | Image convert, resize, crop, rotate, flip, compress, watermark, ICC profile application, colorspace conversion, strip-profile, flattened redaction | ImageMagick License (external) |
| `pandoc` | `pandoc` | `--version` | Markup/ebook conversion (`md -> docx/pdf`, `epub -> pdf`) | `GPL-2.0+` (external) |
| `libreoffice` | `soffice` | `--version` | Headless document-to-PDF conversion | `MPL-2.0` (external) |
| `exiftool` | `exiftool` | `-ver` | EXIF/XMP/IPTC JSON inspect & separate-file metadata strip | `Artistic-1.0-Perl` / `GPL-1.0+` (external) |
| `ocrmypdf` | `ocrmypdf` | `--version` | OCR to searchable PDF/A | MPL-2.0 (external) |
| `tesseract` | `tesseract` | N/A (auxiliary CLI adapter) | Image-to-PDF OCR fixture path | Apache-2.0 (external) |
| `pdftk` | `pdftk` | `--version` | AcroForm fill and flatten | GPL-2.0+ (external) |
| `verapdf` | `verapdf` | `--version` | PDF/A validation report | GPL/LGPL (external) |
| `mutool` | `mutool` | `-v` | Annotation-preserving PDF clean/rewrite | AGPL-3.0 (external) |
| `7z` | `7z` | N/A (auxiliary CLI adapter) | 7Z creation, listing, and extraction after CLI member-name validation | LGPL-2.1+ (external) |
| `unrar` | `unrar` | N/A (auxiliary CLI adapter) | RAR listing and extraction after CLI member-name validation; no built-in bomb budget | UnRAR restriction (external) |
| `fontforge` | `fontforge` | `--version` | Font conversion | GPL-3.0+ (external) |
| `fonttools` | `python3` + fontTools | N/A (auxiliary Python adapter) | WOFF2 compression and decompression through `ttLib.woff2` | MIT (external) |
| `assimp` | `assimp` | `version` | Mesh inspection and conversion | BSD-3-Clause (external) |

## CLI wiring audit

The provider crate exports shell-free invocation builders for the operations
above. Some CLI paths invoke those builders directly through a structured
process command rather than through a `Provider` descriptor; the table below
distinguishes adapter availability from user-facing CLI wiring:

| Adapter capability | CLI status | Current command |
|---|---|---|
| FFmpeg transcode, probe, audio extraction | Wired | `media` / `convert` |
| FFmpeg concat-manifest, trim, crop, rotate, frame, subtitles, normalize | Wired | `media` / `edit` |
| FFmpeg multi-input merge, loudness measurement, two-pass normalization, explicit hardware encode | Wired | `media` |
| QPDF check, merge, split, reorder, rotate, extract, compress, encrypt/decrypt, JSON inspection | Wired | `pdf` |
| OCRmyPDF, Tesseract OCR, pdftk forms, veraPDF validation | Wired | `pdf` |
| MuPDF clean and QPDF form/annotation inspection | Wired | `pdf clean` / `pdf inspect-annotations` |
| ImageMagick conversion and image operations | Wired | `convert` / `edit image` (including `apply-profile` and `colorspace`) |
| LibreOffice document conversion | Wired | `convert` |
| Pandoc conversion | Wired | `convert` |
| 7z/RAR safe extraction and 7z creation | Wired | `archive create|list|extract` |
| FontForge, FontTools WOFF2, Assimp inspection/conversion | Wired | `font` / `mesh` commands; live delegate evidence remains capability-gated |

Provider-level operations, direct conversion-graph edges, and CLI commands are
separate scopes. The conversion graph intentionally exposes only selected
edges; the presence of an adapter does not imply arbitrary conversion between
every format listed in `docs/FORMATS.md`. Invocation contracts are covered by
`crates/providers/tests/adapter_contracts.rs` and installed-provider execution
is covered by `live_p02.rs` where the binary is available.

## P02 qualification boundary

The executable dependency set and live-runner groups are machine-readable in
`tests/provider_matrix.json`. The `live-providers` CI job installs that set and
sets `OMNIFORM_P02_STRICT=1`; missing declared dependencies therefore fail the
qualification job instead of being silently skipped. The live suite exercises
the installed archive, image, media, PDF OCR/cleaning, office/ebook/LaTeX,
font, and mesh paths. The matrix jobs also execute the live suite after each
dependency group is installed.

RAR creation is intentionally not claimed: the supported Ubuntu runner has no
redistributable RAR creator. The `unrar` adapter remains available for a user
installation and validates member names before extraction. `veraPDF` remains a
host-installed PDF/A validator because it is not an Ubuntu archive package.
AcroForm filling has an adapter contract and dependency probe but still needs a
redistributable form fixture for live fill evidence. Likewise, CI proves
explicit FFmpeg encoder selection and successful encoding;
it does not claim hardware acceleration from a software-only runner.
