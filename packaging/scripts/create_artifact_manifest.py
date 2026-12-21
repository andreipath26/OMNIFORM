#!/usr/bin/env python3
"""Create the immutable manifest for one qualified installer artifact."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--artifact-dir", type=Path, required=True)
    parser.add_argument("--platform", required=True)
    parser.add_argument("--format", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--source-revision", default=os.environ.get("GITHUB_SHA", "unknown"))
    args = parser.parse_args()
    if not args.artifact_dir.is_dir():
        raise SystemExit(f"artifact directory does not exist: {args.artifact_dir}")
    files = sorted(
        path for path in args.artifact_dir.iterdir()
        if path.is_file() and path.name not in {"SHA256SUMS", "build-manifest.json"}
        and not path.name.endswith(".sig")
    )
    if not files:
        raise SystemExit("no installer artifact was produced")
    artifacts = []
    for path in files:
        data = path.read_bytes()
        artifacts.append({
            "name": path.name,
            "size": len(data),
            "sha256": hashlib.sha256(data).hexdigest(),
        })
    manifest = {
        "schema_version": 1,
        "product": "OMNIFORM",
        "platform": args.platform,
        "format": args.format,
        "version": args.version,
        "source_revision": args.source_revision,
        "installers_built": True,
        "artifacts": artifacts,
    }
    (args.artifact_dir / "build-manifest.json").write_text(
        json.dumps(manifest, indent=2) + "\n", encoding="utf-8"
    )
    print(f"manifested {len(artifacts)} installer artifact(s)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
