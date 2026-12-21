#!/usr/bin/env python3
"""Validate the minimum CycloneDX contract required for a release SBOM."""

from __future__ import annotations

import argparse
import json
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("sbom", type=Path)
    parser.add_argument("--source-revision", required=True)
    args = parser.parse_args()
    try:
        document = json.loads(args.sbom.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise SystemExit(f"invalid SBOM JSON: {exc}")
    if document.get("bomFormat") != "CycloneDX":
        raise SystemExit("SBOM is not CycloneDX")
    if str(document.get("specVersion", "")) not in {"1.4", "1.5", "1.6"}:
        raise SystemExit("unsupported CycloneDX specVersion")
    components = document.get("components")
    if not isinstance(components, list) or not components:
        raise SystemExit("SBOM must contain at least one component")
    metadata = document.get("metadata", {})
    properties = metadata.get("properties", []) if isinstance(metadata, dict) else []
    revisions = {item.get("value") for item in properties if isinstance(item, dict) and item.get("name") == "omniform:source-revision"}
    if args.source_revision not in revisions:
        raise SystemExit("SBOM does not record the checked-out source revision")
    for component in components:
        if not isinstance(component, dict) or not component.get("name") or not component.get("version"):
            raise SystemExit("every SBOM component requires name and version")
    print(f"SBOM valid: {len(components)} component(s)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
