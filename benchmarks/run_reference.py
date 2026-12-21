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
import statistics
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path)
    parser.add_argument("--max-wall-ms", type=float)
    parser.add_argument("--max-rss-kib", type=int)
    parser.add_argument("--iterations", type=int, default=3)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    binary = root / "target" / "release" / ("omniform.exe" if os.name == "nt" else "omniform")
    if not binary.exists():
        print(f"missing release binary: {binary}", file=sys.stderr)
        return 2
    if args.iterations < 1:
        parser.error("--iterations must be at least 1")
    command = [str(binary), "bench"]
    time_wrapper = "/usr/bin/time" if Path("/usr/bin/time").is_file() else shutil.which("time")
    if time_wrapper and os.name != "nt":
        command = [time_wrapper, "-v", *command]
    samples = []
    processes = []
    for _ in range(args.iterations):
        started = time.monotonic()
        process = subprocess.run(command, cwd=root, capture_output=True, text=True, check=False)
        elapsed_ms = round((time.monotonic() - started) * 1000, 3)
        rss = None
        for line in process.stderr.splitlines():
            if "Maximum resident set size" in line:
                try:
                    rss = int(line.rsplit(":", 1)[1].strip())
                except ValueError:
                    pass
        samples.append({"wall_ms": elapsed_ms, "max_rss_kib": rss})
        processes.append(process)
    process = processes[-1]
    exit_code = next((item.returncode for item in processes if item.returncode != 0), 0)
    stderr = process.stderr
    elapsed_ms = round(statistics.median(item["wall_ms"] for item in samples), 3)
    rss_values = [item["max_rss_kib"] for item in samples if item["max_rss_kib"] is not None]
    max_rss_kib = max(rss_values) if rss_values else None
    record = {
        "schema_version": 3,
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
        "exit_code": exit_code,
        "wall_ms": elapsed_ms,
        "max_rss_kib": max_rss_kib,
        "samples": samples,
        "stdout": process.stdout,
        "stderr": stderr if max_rss_kib is None else "",
    }
    output = args.output or Path(os.environ.get("OMNIFORM_BENCH_OUTPUT", root / "benchmarks" / "latest.json"))
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    from validate_result import validate
    validate(output, args.max_wall_ms, args.max_rss_kib)
    print(json.dumps({k: record[k] for k in ("exit_code", "wall_ms", "max_rss_kib")}))
    return exit_code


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
