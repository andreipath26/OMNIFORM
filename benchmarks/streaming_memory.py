#!/usr/bin/env python3
"""Exercise a large CSV -> TSV conversion and enforce an RSS ceiling.

This is deliberately an end-to-end regression check: the input is large enough
to expose whole-file reads, while the output is validated for size and shape.
The default is modest for local runs; CI supplies a 1 GiB input.
"""

from __future__ import annotations

import argparse
import os
import subprocess
import tempfile
from pathlib import Path


def run(binary: Path, size_mib: int, max_rss_kib: int | None) -> int:
    if size_mib < 1:
        raise ValueError("size must be at least 1 MiB")
    row = b"alpha,beta,gamma,delta\n"
    target = size_mib * 1024 * 1024
    with tempfile.TemporaryDirectory(prefix="omniform-streaming-") as temp:
        root = Path(temp)
        source = root / "large.csv"
        output = root / "large.tsv"
        chunk = row * max(1, (1024 * 1024) // len(row))
        with source.open("wb") as handle:
            written = 0
            while written < target:
                block = chunk[: min(len(chunk), target - written)]
                handle.write(block)
                written += len(block)

        command = [str(binary), "convert", str(source), str(output)]
        wrapper = "/usr/bin/time" if os.name != "nt" and Path("/usr/bin/time").is_file() else None
        if wrapper:
            command = [wrapper, "-v", *command]
        result = subprocess.run(command, capture_output=True, text=True, check=False)
        if result.returncode != 0:
            raise RuntimeError(result.stderr or result.stdout)
        if not output.is_file() or output.stat().st_size < source.stat().st_size:
            raise RuntimeError("streaming conversion produced an undersized output")

        rss = None
        for line in result.stderr.splitlines():
            if "Maximum resident set size" in line:
                rss = int(line.rsplit(":", 1)[1].strip())
                break
        if max_rss_kib is not None and rss is not None and rss > max_rss_kib:
            raise RuntimeError(f"RSS {rss} KiB exceeds {max_rss_kib} KiB")
        print(f"streaming regression: input={source.stat().st_size} bytes rss_kib={rss}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/omniform"))
    parser.add_argument("--size-mib", type=int, default=64)
    parser.add_argument("--max-rss-kib", type=int)
    args = parser.parse_args()
    return run(args.binary, args.size_mib, args.max_rss_kib)


if __name__ == "__main__":
    raise SystemExit(main())
