#!/usr/bin/env python3
"""Validate a reference benchmark result and enforce optional regressions."""

from __future__ import annotations

import argparse
import json
from pathlib import Path


REQUIRED = {"schema_version", "host", "command", "exit_code", "wall_ms", "max_rss_kib"}


def validate(path: Path, max_wall_ms: float | None = None, max_rss_kib: int | None = None) -> dict:
    result = json.loads(path.read_text(encoding="utf-8"))
    missing = REQUIRED - result.keys()
    if missing:
        raise ValueError(f"missing benchmark fields: {sorted(missing)}")
    if result["schema_version"] not in (2, 3):
        raise ValueError("unsupported benchmark schema")
    if result["schema_version"] >= 3:
        samples = result.get("samples")
        if not isinstance(samples, list) or not samples:
            raise ValueError("schema 3 benchmarks require samples")
        for sample in samples:
            if not isinstance(sample, dict) or not isinstance(sample.get("wall_ms"), (int, float)):
                raise ValueError("benchmark samples require wall_ms")
    if not isinstance(result["host"], dict) or not result["host"].get("platform"):
        raise ValueError("host platform is required")
    if not isinstance(result["command"], list) or not result["command"]:
        raise ValueError("command must be a non-empty list")
    if result["exit_code"] != 0:
        raise ValueError(f"benchmark command failed with exit code {result['exit_code']}")
    if not isinstance(result["wall_ms"], (int, float)) or result["wall_ms"] < 0:
        raise ValueError("wall_ms must be non-negative")
    rss = result["max_rss_kib"]
    if rss is not None and (not isinstance(rss, int) or rss < 0):
        raise ValueError("max_rss_kib must be null or a non-negative integer")
    if max_wall_ms is not None and result["wall_ms"] > max_wall_ms:
        raise ValueError(f"wall time {result['wall_ms']}ms exceeds {max_wall_ms}ms")
    if max_rss_kib is not None and rss is not None and rss > max_rss_kib:
        raise ValueError(f"RSS {rss}KiB exceeds {max_rss_kib}KiB")
    return result


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("result", type=Path)
    parser.add_argument("--max-wall-ms", type=float)
    parser.add_argument("--max-rss-kib", type=int)
    args = parser.parse_args()
    try:
        result = validate(args.result, args.max_wall_ms, args.max_rss_kib)
    except (OSError, json.JSONDecodeError, ValueError) as exc:
        parser.error(str(exc))
    print(json.dumps({"wall_ms": result["wall_ms"], "max_rss_kib": result["max_rss_kib"]}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
