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
import subprocess
import sys
import time
from pathlib import Path


def main() -> int:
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
        "schema_version": 1,
        "platform": platform.platform(),
        "python": platform.python_version(),
        "command": command,
        "exit_code": process.returncode,
        "wall_ms": elapsed_ms,
        "max_rss_kib": max_rss_kib,
        "stdout": process.stdout,
        "stderr": stderr if max_rss_kib is None else "",
    }
    output = Path(os.environ.get("OMNIFORM_BENCH_OUTPUT", root / "benchmarks" / "latest.json"))
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({k: record[k] for k in ("exit_code", "wall_ms", "max_rss_kib")}))
    return process.returncode


if __name__ == "__main__":
    raise SystemExit(main())
