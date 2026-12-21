# Supported Format Matrix

Formats are detected by bounded magic-byte inspection (`inspect_file`) with extension fallback. Unsupported conversions fail explicitly rather than faking output.

| Category | Formats Detected | Built-in Pure-Rust Operations | External Provider Operations |
|---|---|---|---|
| **Images** | PNG, JPEG, GIF, WebP, BMP, TIFF, AVIF, HEIF/HEIC, JXL, PSD, EXR, SVG, ICO, ICNS, RAW, PPM/PGM/PBM | `bmp <-> ppm` (24-bit lossless) | `ffmpeg` (`png/jpg/webp/bmp/tiff`), `imagemagick` (`svg/ico/png`, resize, crop, rotate, compress, flattened redact) |
| **Audio** | MP3, WAV, FLAC, OGG | Inspection, SHA-256 | `ffmpeg` (`wav/flac/mp3/ogg`, extract audio, trim, loudnorm) |
| **Video** | MP4, MKV, MOV, WebM | Inspection, SHA-256 | `ffmpeg` (transcode, remux, extract audio, trim, probe) |
| **PDF** | PDF | Inspection, SHA-256 | `qpdf` (`check`, `merge`, `rotate`, `extract-pages`), `imagemagick` (flattened permanent redaction) |
| **Documents** | DOC, DOCX, ODT, RTF, TXT, MD, HTML, XLS, XLSX, ODS, PPT, PPTX, ODP, EPUB, LaTeX | `md -> html`, `html -> txt`, `dedupe` | `libreoffice` (`docx/odt/rtf/txt/html -> pdf`), `pandoc` (`md -> docx/pdf`, `epub -> pdf`) |
| **Structured Data** | JSON, JSONL, YAML/YML, TOML, XML, CSV, TSV | `json` format/validate, `yaml -> json`, `toml -> json`, `xml` validate, `csv <-> tsv`, `csv -> jsonl`, `filter-csv`, `dedupe` | — |
| **Archives** | ZIP, TAR, GZIP, BZIP2, XZ, Zstd, 7Z, RAR | `tar` & stored `zip` (`create`, `list`, `extract` with traversal, link & bomb limits) | — (compressed `zip` deflate/7z/rar extraction requires external extractor) |
| **Fonts** | TTF, OTF, WOFF, WOFF2 | `omniform font` SFNT/WOFF header & table inspection | — |
| **3D / Mesh** | GLB, GLTF, OBJ, STL | Magic-byte & extension detection (`inspect`) | — (no mesh conversion engine bundled) |
