#!/usr/bin/env python3
"""Validate OMNIFORM release metadata and packaging templates."""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = ROOT / "packaging" / "release-manifest.toml"


def fail(message: str) -> None:
    raise SystemExit(f"release validation failed: {message}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--artifact-dir", type=Path)
    args = parser.parse_args()

    required = [
        ROOT / "packaging" / "README.md",
        MANIFEST,
        ROOT / "packaging/deb/control.in",
        ROOT / "packaging/deb/omniform.desktop",
        ROOT / "packaging/appimage/AppRun.in",
        ROOT / "packaging/appimage/omniform.desktop",
        ROOT / "packaging/windows/installer.wxs.in",
        ROOT / "packaging/windows/installer.nsi.in",
        ROOT / "packaging/macos/Info.plist.in",
        ROOT / "packaging/macos/distribution.xml.in",
        ROOT / "packaging/flatpak/org.omniform.OMNIFORM.yml.in",
        ROOT / "packaging/arch/PKGBUILD.in",
        ROOT / "packaging/scripts/verify-signatures.sh",
        ROOT / "packaging/scripts/verify-checksums.sh",
        ROOT / "packaging/scripts/create_artifact_manifest.py",
        ROOT / "packaging/scripts/validate_sbom.py",
    ]
    for path in required:
        if not path.is_file():
            fail(f"missing {path.relative_to(ROOT)}")

    try:
        manifest = tomllib.loads(MANIFEST.read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError) as exc:
        fail(f"invalid release manifest: {exc}")
    if manifest.get("schema_version") != 1 or manifest.get("product") != "OMNIFORM":
        fail("manifest has an unsupported schema or product")
    release = manifest.get("release", {})
    signing = manifest.get("signing", {})
    if release.get("checksum_algorithm") != "sha256":
        fail("manifest must use SHA-256 checksums")
    if release.get("installers_built") is not False:
        fail("scaffolding cannot declare installers built")
    if signing.get("required_for_publishing") is not True:
        fail("signing must be required for publishing")
    if "{{VERSION}}" not in (ROOT / "packaging/windows/installer.wxs.in").read_text(encoding="utf-8"):
        fail("Windows template lacks a version marker")
    for template in (
        ROOT / "packaging/windows/installer.nsi.in",
        ROOT / "packaging/macos/distribution.xml.in",
        ROOT / "packaging/arch/PKGBUILD.in",
    ):
        if "{{VERSION}}" not in template.read_text(encoding="utf-8"):
            fail(f"{template.relative_to(ROOT)} lacks a version marker")
    wix = (ROOT / "packaging/windows/installer.wxs.in").read_text(encoding="utf-8")
    if "{{STAGE}}" not in wix or "omniform-desktop.exe" not in wix:
        fail("WiX template lacks staged CLI/GUI payload wiring")
    flatpak = ROOT / "packaging/flatpak/org.omniform.OMNIFORM.yml.in"
    if "org.omniform.OMNIFORM" not in flatpak.read_text(encoding="utf-8"):
        fail("Flatpak manifest has an invalid app id")

    artifact_dir = args.artifact_dir
    if artifact_dir is not None:
        if not artifact_dir.is_dir():
            fail(f"artifact directory does not exist: {artifact_dir}")
        build_manifest = artifact_dir / "build-manifest.json"
        checksums = artifact_dir / "SHA256SUMS"
        if not build_manifest.is_file() or not checksums.is_file():
            fail("staged artifacts require build-manifest.json and SHA256SUMS")
        try:
            built = json.loads(build_manifest.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            fail(f"invalid build manifest: {exc}")
        artifacts = built.get("artifacts")
        if built.get("product") != "OMNIFORM" or built.get("installers_built") is not True or not isinstance(artifacts, list):
            fail("invalid staged build manifest")
        if not built.get("source_revision") or built.get("source_revision") == "unknown":
            fail("staged build manifest must record a source revision")
        listed = {}
        for line in checksums.read_text(encoding="utf-8").splitlines():
            digest, separator, name = line.partition("  ")
            if not separator or len(digest) != 64:
                fail("malformed SHA256SUMS entry")
            listed[name] = digest
        for artifact in artifacts:
            if not isinstance(artifact, dict) or not isinstance(artifact.get("name"), str):
                fail("each staged artifact must have a name")
            path = artifact_dir / artifact["name"]
            if path.parent != artifact_dir:
                fail(f"artifact escapes staging directory: {artifact['name']}")
            if not path.is_file():
                fail(f"missing staged artifact {artifact['name']}")
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            if artifact.get("size") != path.stat().st_size:
                fail(f"size mismatch for {path.name}")
            if digest != artifact.get("sha256") or listed.get(path.name) != digest:
                fail(f"checksum mismatch for {path.name}")
        if not artifacts:
            fail("staged build manifest contains no installer artifacts")
        print(f"staged artifacts: {len(artifacts)} verified")
    else:
        print("staged artifacts: not requested")
    print("release metadata and packaging templates: OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
