#!/usr/bin/env python3
"""Validate OMNIFORM release metadata and packaging templates."""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = ROOT / "packaging" / "release-manifest.toml"


def fail(message: str) -> None:
    raise SystemExit(f"release validation failed: {message}")


def main() -> int:
    required = [
        ROOT / "packaging" / "README.md",
        MANIFEST,
        ROOT / "packaging/deb/control.in",
        ROOT / "packaging/deb/omniform.desktop",
        ROOT / "packaging/appimage/AppRun.in",
        ROOT / "packaging/appimage/omniform.desktop",
        ROOT / "packaging/windows/installer.wxs.in",
        ROOT / "packaging/macos/Info.plist.in",
    ]
    for path in required:
        if not path.is_file():
            fail(f"missing {path.relative_to(ROOT)}")

    text = MANIFEST.read_text(encoding="utf-8")
    for marker in ('product = "OMNIFORM"', 'checksum_algorithm = "sha256"',
                   'installers_built = false', 'required_for_publishing = true'):
        if marker not in text:
            fail(f"manifest missing {marker!r}")
    if "installers_built = true" in text:
        fail("scaffolding cannot declare installers built")
    if "{{VERSION}}" not in (ROOT / "packaging/windows/installer.wxs.in").read_text(encoding="utf-8"):
        fail("Windows template lacks a version marker")

    print("release metadata and packaging scaffolding: OK")
    print("installer builds: NOT performed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
