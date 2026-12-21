# Provider Capability Matrix

All external providers are invoked as isolated child processes via structured argument arrays (never shell interpolation). Missing providers are reported truthfully by `omniform doctor`.

| Provider | Binary (`PATH`) | Version Probe Flag | Capabilities Declared | License Boundary |
|---|---|---|---|---|
| `builtin-data` | Built-in | N/A | JSON, YAML, TOML, XML, CSV, TSV, JSONL, MD, HTML, TXT, `dedupe`, `filter-csv`, SHA-256; bounded streaming is currently implemented only for CSV → TSV and CSV → JSONL (plus SHA-256) | `Apache-2.0` |
| `builtin-image` | Built-in | N/A | 24-bit `bmp <-> ppm` | `Apache-2.0` |
| `builtin-archive` | Built-in | N/A | POSIX ustar `.tar` (`create`, `list`, `extract`, `add`, `remove`) & stored `.zip` (`create`, `list`, `extract`) plus safe-validator handoff for gzip/bzip2/xz/zstd streams | `Apache-2.0` |
| `ffmpeg` | `ffmpeg` / `ffprobe` | `-version` | Transcode, concat merge, audio extraction, frame extraction, probe, trim, crop, rotate, subtitles, measured loudness normalization, explicit hardware encoder selection | `LGPL-2.1+` / `GPL-2.0+` (external) |
| `qpdf` | `qpdf` | `--version` | PDF `check`, `merge`, `split`, `reorder`, `rotate`, `extract-pages`, `compress`, `encrypt`, `decrypt` | `Apache-2.0` (external) |
| `imagemagick` | `magick` or `convert` | `--version` | Image convert, resize, crop, rotate, flip, compress, watermark, ICC profile application, colorspace conversion, strip-profile, flattened redaction | ImageMagick License (external) |
| `pandoc` | `pandoc` | `--version` | Markup/ebook conversion (`md -> docx/pdf`, `epub -> pdf`) | `GPL-2.0+` (external) |
| `libreoffice` | `soffice` | `--version` | Headless document-to-PDF conversion | `MPL-2.0` (external) |
| `exiftool` | `exiftool` | `-ver` | EXIF/XMP/IPTC JSON inspect & separate-file metadata strip | `Artistic-1.0-Perl` / `GPL-1.0+` (external) |
| `ocrmypdf` | `ocrmypdf` | `--version` | OCR to searchable PDF/A | MPL-2.0 (external) |
| `tesseract` | `tesseract` | `--version` | Image-to-PDF OCR fixture path | Apache-2.0 (external) |
| `pdftk` | `pdftk` | `--version` | AcroForm fill and flatten | GPL-2.0+ (external) |
| `verapdf` | `verapdf` | `--version` | PDF/A validation report | GPL/LGPL (external) |
| `mutool` | `mutool` | `-v` | Annotation-preserving PDF clean/rewrite | AGPL-3.0 (external) |
| `7z` | `7z` | `i`/`l` | 7Z creation, listing, and extraction after CLI member-name validation | LGPL-2.1+ (external) |
| `unrar` | `unrar` | `-?` | RAR listing and extraction after CLI member-name validation; no built-in bomb budget | UnRAR restriction (external) |
| `fontforge` | `fontforge` | `--version` | Font conversion | GPL-3.0+ (external) |
| `fonttools` | `python3` + fontTools | N/A | WOFF2 compression and decompression through `ttLib.woff2` | MIT (external) |
| `assimp` | `assimp` | `version` | Mesh inspection and conversion | BSD-3-Clause (external) |

## CLI wiring audit

The provider crate exports a complete, shell-free invocation builder for each
capability above. The current CLI wiring is intentionally distinguished from
library availability:

| Adapter capability | CLI status | Current command |
|---|---|---|
| FFmpeg transcode, probe, audio extraction | Wired | `media` / `convert` |
| FFmpeg concat-manifest, trim, crop, rotate, frame, subtitles, normalize | Wired | `media` / `edit` |
| FFmpeg multi-input merge, loudness measurement, two-pass normalization, explicit hardware encode | Library-only | Requires a CLI subcommand before it can be advertised as user-facing |
| QPDF check, merge, split, reorder, rotate, extract, compress, encrypt/decrypt, JSON inspection | Wired | `pdf` |
| OCRmyPDF, Tesseract OCR, pdftk forms, veraPDF validation | Wired | `pdf` |
| MuPDF clean and QPDF form/annotation inspection | Wired | `pdf clean` / `pdf inspect-annotations` |
| ImageMagick conversion and image operations | Wired | `convert` / `edit image` (including `apply-profile` and `colorspace`) |
| LibreOffice document conversion | Wired | `convert` |
| Pandoc conversion | Wired | `convert` |
| 7z/RAR safe extraction and 7z creation | Wired | `archive create|list|extract` |
| FontForge, FontTools WOFF2, Assimp inspection/conversion | Wired | `font` / `mesh` commands; live delegate evidence remains capability-gated |

The library-only rows are not marked complete. They are kept explicit so a
provider adapter cannot be mistaken for a finished CLI feature. Their
invocation contracts are covered by `crates/providers/tests/adapter_contracts.rs`
and installed-provider execution is covered by `live_p02.rs` where the binary
is available.
