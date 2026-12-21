#!/usr/bin/env python3
"""Run the reproducible local benchmark and capture resource telemetry.

The runner is intentionally dependency-free. It records wall time and, when
available, Linux /usr/bin/time maximum RSS. The same JSON shape is usable on
other hosts; unavailable counters are written as null instead of guessed.
"""

from __future__ import annotations

import json
import os
import platform
import shutil
import socket
import subprocess
import sys
import time
import argparse
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path)
    parser.add_argument("--max-wall-ms", type=float)
    parser.add_argument("--max-rss-kib", type=int)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    binary = root / "target" / "release" / ("omniform.exe" if os.name == "nt" else "omniform")
    if not binary.exists():
        print(f"missing release binary: {binary}", file=sys.stderr)
        return 2
    command = [str(binary), "bench"]
    time_wrapper = shutil.which("/usr/bin/time")
    if time_wrapper and os.name != "nt":
        command = [time_wrapper, "-v", *command]
    started = time.monotonic()
    process = subprocess.run(command, cwd=root, capture_output=True, text=True, check=False)
    elapsed_ms = round((time.monotonic() - started) * 1000, 3)
    stderr = process.stderr
    max_rss_kib = None
    for line in stderr.splitlines():
        if "Maximum resident set size" in line:
            try:
                max_rss_kib = int(line.rsplit(":", 1)[1].strip())
            except ValueError:
                pass
    record = {
        "schema_version": 2,
        "host": {
            "hostname": socket.gethostname(),
            "platform": platform.platform(),
            "processor": platform.processor(),
            "python": platform.python_version(),
            "logical_cpus": os.cpu_count(),
            "total_memory_bytes": _linux_meminfo("MemTotal"),
            "available_memory_bytes": _linux_meminfo("MemAvailable"),
            "disk_free_bytes": shutil.disk_usage(root).free,
        },
        "platform": platform.platform(),
        "python": platform.python_version(),
        "command": command,
        "exit_code": process.returncode,
        "wall_ms": elapsed_ms,
        "max_rss_kib": max_rss_kib,
        "stdout": process.stdout,
        "stderr": stderr if max_rss_kib is None else "",
    }
    output = args.output or Path(os.environ.get("OMNIFORM_BENCH_OUTPUT", root / "benchmarks" / "latest.json"))
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    from validate_result import validate
    validate(output, args.max_wall_ms, args.max_rss_kib)
    print(json.dumps({k: record[k] for k in ("exit_code", "wall_ms", "max_rss_kib")}))
    return process.returncode


def _linux_meminfo(field: str) -> int | None:
    """Return a kernel-reported memory value, never an estimate."""
    path = Path("/proc/meminfo")
    if not path.is_file():
        return None
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        key, _, value = line.partition(":")
        if key == field:
            parts = value.strip().split()
            if parts and parts[0].isdigit():
                return int(parts[0]) * (1024 if len(parts) > 1 and parts[1] == "kB" else 1)
    return None


if __name__ == "__main__":
    raise SystemExit(main())
