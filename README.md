# OMNIFORM-
A cross-platform, offline-first file transformation platform featuring an intuitive radial interface, universal file conversion, advanced editing, compression, metadata management, batch processing, automated workflows, extensible plugins and optional local AI. Built for Linux, Windows and macOS with performance and privacy at its core.
# OMNIFORM

Every format. One application.

OMNIFORM is an offline-first, cross-platform file transformation platform for Linux, Windows, and macOS. The shared engine is written in Rust; the desktop shell and native integrations remain separate from the processing core.

## Current status

The repository is moving from the P00 foundation into the first implementation batch. The current branch adds the core inspection/job primitives, provider contracts, a Qt/QML desktop shell, platform integration scaffolding, security tests, and CI smoke checks as those workstreams land.

## Build

```bash
cargo test --workspace
cargo run -p omniform -- --help
```

Core operations are local by default. The project does not upload files or require an account. Provider dependencies will be detected explicitly before use, and source files are preserved by default.

See [docs/ROADMAP.md](docs/ROADMAP.md), [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), and [docs/GATES.md](docs/GATES.md) for the implementation plan and acceptance criteria.
