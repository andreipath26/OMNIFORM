# Provider Capability Matrix

All external providers are invoked as isolated child processes via structured argument arrays (never shell interpolation). Missing providers are reported truthfully by `omniform doctor`.

| Provider | Binary (`PATH`) | Version Probe Flag | Capabilities Declared | License Boundary |
|---|---|---|---|---|
| `builtin-data` | Built-in | N/A | JSON, YAML, TOML, XML, CSV, TSV, JSONL, MD, HTML, TXT, `dedupe`, `filter-csv`, SHA-256 | `Apache-2.0` |
| `builtin-image` | Built-in | N/A | 24-bit `bmp <-> ppm` | `Apache-2.0` |
| `builtin-archive` | Built-in | N/A | POSIX ustar `.tar` & stored `.zip` (`create`, `list`, `extract` with traversal/link/budget guards) | `Apache-2.0` |
| `ffmpeg` | `ffmpeg` / `ffprobe` | `-version` | Transcode, audio extraction, probe, trim, loudness normalization | `LGPL-2.1+` / `GPL-2.0+` (external) |
| `qpdf` | `qpdf` | `--version` | PDF `check`, `merge`, `rotate`, `extract-pages` | `Apache-2.0` (external) |
| `imagemagick` | `magick` or `convert` | `--version` | Image convert, resize, crop, rotate, compress, flattened redaction | ImageMagick License (external) |
| `pandoc` | `pandoc` | `--version` | Markup/ebook conversion (`md -> docx/pdf`, `epub -> pdf`) | `GPL-2.0+` (external) |
| `libreoffice` | `soffice` | `--version` | Headless document-to-PDF conversion | `MPL-2.0` (external) |
| `exiftool` | `exiftool` | `-ver` | EXIF/XMP/IPTC JSON inspect & separate-file metadata strip | `Artistic-1.0-Perl` / `GPL-1.0+` (external) |
