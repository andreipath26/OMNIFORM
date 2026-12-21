#!/usr/bin/env python3
"""Generate a dependency SBOM from Cargo metadata without network access."""

from __future__ import annotations

import argparse
import json
import os
import subprocess
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--source-revision", default=os.environ.get("GITHUB_SHA", "unknown"))
    args = parser.parse_args()
    result = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked"],
        check=True, capture_output=True, text=True,
    )
    metadata = json.loads(result.stdout)
    components = []
    for package in sorted(metadata["packages"], key=lambda item: (item["name"], item["version"])):
        component = {
            "type": "library",
            "name": package["name"],
            "version": package["version"],
            "scope": "required",
        }
        if package.get("license"):
            license_value = package["license"]
            if any(operator in license_value for operator in (" OR ", " AND ", " WITH ")):
                component["licenses"] = [{"expression": license_value}]
            else:
                component["licenses"] = [{"license": {"id": license_value}}]
        components.append(component)
    document = {
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "serialNumber": "urn:uuid:omniform-" + args.source_revision,
        "version": 1,
        "metadata": {
            "component": {"type": "application", "name": "OMNIFORM", "version": "0.1.0"},
            "properties": [{"name": "omniform:source-revision", "value": args.source_revision}],
        },
        "components": components,
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8")
    print(f"generated SBOM with {len(components)} component(s)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
