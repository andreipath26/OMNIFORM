# Supported Format Matrix

The external-operation cells below describe provider-level operations and CLI
commands. They are not a claim that every pair is a direct conversion-graph
edge; `omniform graph <FORMAT>` reports the exact currently registered edges.

Formats are detected by bounded magic-byte inspection (`inspect_file`) with extension fallback. Unsupported conversions fail explicitly rather than faking output.

| Category | Formats Detected | Built-in Pure-Rust Operations | External Provider Operations |
|---|---|---|---|
| **Images** | PNG, JPEG, GIF, WebP, BMP, TIFF, AVIF, HEIF/HEIC, JXL, PSD, EXR, SVG, ICO, ICNS, RAW, PPM/PGM/PBM | `bmp <-> ppm` (24-bit lossless) | `ffmpeg` (`png/jpg/webp/bmp/tiff`), `imagemagick` (`svg/ico/png/gif/tiff`, resize, crop, rotate, flip, compress, watermark, ICC profile application, colorspace conversion, strip-profile, flattened redact), `exiftool` metadata inspection/write/strip |
| **Audio** | MP3, WAV, FLAC, OGG | Inspection, streaming SHA-256 | `ffmpeg` (`wav/flac/mp3/ogg`, extract audio, trim, concat merge, measured loudness normalization, hardware encoder selection) |
| **Video** | MP4, MKV, MOV, WebM | Inspection, streaming SHA-256 | `ffmpeg` (transcode, remux, concat merge, extract audio, extract-frame, trim, crop, rotate, subtitles, probe, explicit hardware encoding) |
| **PDF** | PDF | Inspection, streaming SHA-256 | `qpdf` (`check`, `merge`, `split`, `reorder`, `rotate`, `extract-pages`, `compress`, `encrypt`, `decrypt`, JSON form/annotation inspection), `ocrmypdf` (searchable PDF/A OCR), `pdftk` (form fill/flatten), `verapdf` (PDF/A validation), `mutool` (annotation-preserving clean), `imagemagick` (flattened permanent redaction) |
| **Documents** | DOC, DOCX, ODT, RTF, TXT, MD, HTML, XLS, XLSX, ODS, PPT, PPTX, ODP, EPUB, LaTeX | `md -> html`, `html -> txt`, `dedupe` | `libreoffice` (selected export formats for Office/ODF/RTF inputs), `pandoc` (Markdown/EPUB/LaTeX and document conversion); live tests fail on installed-tool errors |
| **Structured Data** | JSON, JSONL, YAML/YML, TOML, XML, CSV, TSV | `json` format/validate, `yaml -> json`, `toml -> json`, `xml` validate, streaming CSV ↔ TSV, CSV → JSONL, JSON/JSONL formatting, BMP/PPM streaming, `filter-csv`, `dedupe` | CSV/TSV, JSON/JSONL, and BMP/PPM CLI transforms use bounded streaming paths. YAML/TOML/XML and `filter-csv` remain parser/string paths. |
| **Archives** | ZIP, TAR, GZIP, BZIP2, XZ, Zstd, 7Z, RAR | `tar` (`create`, `list`, `extract`, `add`, `remove`) & stored `zip` (`create`, `list`, `extract` with traversal, link & bomb limits) | `gzip`/`bzip2`/`xz`/`zstd` codec invocations feed the safe TAR validator. `7z` creation, listing, and extraction use structured invocations; `unrar` CLI extraction first enumerates and rejects unsafe member names, but relies on the external extractor and does not yet provide the built-in TAR/ZIP size-budget guarantees. Live RAR and clean-tool evidence remains outstanding. |
| **Fonts** | TTF, OTF, WOFF, WOFF2 | `omniform font inspect`, SFNT/WOFF header & table inspection | `omniform font convert` (FontForge), `omniform font decompress-woff2`, and `omniform font compress-woff2` (fontTools); live delegate evidence remains capability-gated |
| **3D / Mesh** | GLB, GLTF, OBJ, STL | Magic-byte & extension detection (`inspect`) | `omniform mesh inspect` (Assimp) and `omniform mesh convert` (Assimp export); live delegate evidence remains capability-gated |
