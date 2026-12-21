#!/usr/bin/env python3
"""Stage OMNIFORM release binaries and generate build-manifest.json + SHA256SUMS."""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--platform", required=True)
    parser.add_argument("--architecture", required=True)
    parser.add_argument("--cli", type=Path, required=True)
    parser.add_argument("--desktop", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--source-revision", required=True)
    args = parser.parse_args()

    args.output.mkdir(parents=True, exist_ok=True)
    artifacts = []
    checksum_lines = []

    for src in (args.cli, args.desktop):
        if not src.is_file():
            raise SystemExit(f"missing build artifact: {src}")
        dst = args.output / src.name
        shutil.copy2(src, dst)
        data = dst.read_bytes()
        digest = hashlib.sha256(data).hexdigest()
        artifacts.append(
            {
                "name": dst.name,
                "size": len(data),
                "sha256": digest,
            }
        )
        checksum_lines.append(f"{digest}  {dst.name}")

    (args.output / "SHA256SUMS").write_text("\n".join(checksum_lines) + "\n", encoding="utf-8")
    manifest = {
        "schema_version": 1,
        "product": "OMNIFORM",
        "platform": args.platform,
        "architecture": args.architecture,
        "source_revision": args.source_revision,
        "installers_built": False,
        "artifacts": artifacts,
    }
    (args.output / "build-manifest.json").write_text(
        json.dumps(manifest, indent=2) + "\n", encoding="utf-8"
    )
    print(f"staged {len(artifacts)} artifact(s) in {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
