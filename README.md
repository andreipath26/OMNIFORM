# OMNIFORM — Every format. One application.

The open-source, offline-first file transformation platform for converting, editing, compressing, organizing, and automating files across Linux, Windows, and macOS.

> **Open any file, perform any safe transformation, on any desktop, without uploading it or needing five separate applications.**

## Core Principles

- **Free and open-source** (`Apache-2.0` workspace core; explicit external provider licensing boundaries in [`docs/LICENSING.md`](docs/LICENSING.md))
- **Cross-platform**: Linux, Windows, and macOS
- **Offline-first**: No account requirement, no mandatory network or cloud upload
- **Broad format coverage**: Media, documents, images, archives, metadata, and structured data
- **Powered by reliable engines**: Built-in pure-Rust transformations plus isolated adapters for FFmpeg, LibreOffice, QPDF, ImageMagick, and Pandoc
- **Non-destructive by default**: Atomic temporary staging, collision-safe outputs, and explicit overwrite policies
- **Transparent capability discovery**: Automatic provider and platform capability probing (`omniform doctor`)
- **Simple yet scriptable**: Radial Qt/QML desktop shell backed by a full CLI, conversion graph, and workflow DAGs
- **Extensible & secure**: Permissioned plugin manifests, shell-free process invocation, and archive/path traversal defenses

## Quick Start

```bash
# Inspect file kind, MIME type, and detection source
omniform inspect sample.bin

# Check local runtime, platform integration, and available external providers
omniform doctor

# Query supported conversion paths and loss profiles
omniform graph csv

# Convert non-destructively (atomic output staging)
omniform convert input.csv output.jsonl
omniform batch *.csv --to tsv --outdir out/
omniform dedupe lines.txt unique.txt
omniform copy source.bin dest.bin --backup
omniform hash artifact.tar.gz
omniform workflow pipeline.json
```

## Architecture & Status

- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — Core/UI separation, provider contracts, and security boundaries
- [`docs/ROADMAP.md`](docs/ROADMAP.md) — Phases P00–P09 and acceptance gates
- [`docs/IMPLEMENTATION_STATUS.md`](docs/IMPLEMENTATION_STATUS.md) — Current verified engineering state
- [`docs/GATES.md`](docs/GATES.md) — Gate-by-gate verification evidence

## Visual reference

The following mockups define the intended OMNIFORM visual direction. They are design references for the finished product and do not claim that every shown screen is already implemented.

### Radial desktop shell

![OMNIFORM radial desktop shell reference](docs/design/omniform-radial-shell-reference.jpg)

This reference follows the current Qt/QML shell: a compact frameless window, contextual radial operations, local file drop, provider-aware availability, and local job status.

### Finished product concept

![OMNIFORM finished product concept board](docs/design/omniform-concept-board.jpg)

This concept board shows the intended evolution of the shell into the complete product: conversion workspace, batch queue, workflow builder, and optional local AI assistance.

