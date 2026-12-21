#!/usr/bin/env python3
"""Assert that a built package contains both the CLI and launchable GUI."""

from __future__ import annotations

import argparse
import subprocess
import tempfile
from pathlib import Path


def output(command: list[str]) -> str:
    return subprocess.check_output(command, text=True, stderr=subprocess.STDOUT)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--format", required=True, choices=("deb", "rpm", "appimage", "flatpak", "arch"))
    parser.add_argument("package", type=Path)
    args = parser.parse_args()
    if not args.package.is_file():
        raise SystemExit(f"package does not exist: {args.package}")
    fmt = args.format
    if fmt == "deb":
        listing = output(["dpkg-deb", "--contents", str(args.package)])
        required = ("./usr/bin/omniform\n", "./usr/lib/omniform/omniform-desktop\n")
    elif fmt == "rpm":
        listing = output(["rpm", "-qlp", str(args.package)])
        required = ("/usr/bin/omniform\n", "/usr/lib/omniform/omniform-desktop\n")
    elif fmt == "arch":
        listing = output(["tar", "-tf", str(args.package)])
        required = ("usr/bin/omniform\n", "usr/bin/omniform-desktop\n")
    elif fmt == "appimage":
        with tempfile.TemporaryDirectory(prefix="omniform-appimage-") as temp:
            output_dir = Path(temp) / "extract"
            subprocess.run([str(args.package), "--appimage-extract"], cwd=temp, check=True, capture_output=True)
            listing = "\n".join(str(path.relative_to(temp)) for path in output_dir.rglob("*") if path.is_file()) if output_dir.exists() else ""
        required = ("squashfs-root/AppRun\n", "squashfs-root/usr/bin/omniform\n", "squashfs-root/usr/bin/omniform-desktop\n")
    else:
        manifest = args.package.with_suffix(args.package.suffix + ".manifest")
        if manifest.is_file():
            listing = manifest.read_text(encoding="utf-8")
        else:
            listing = args.package.read_text(encoding="utf-8", errors="replace")
        required = ("command: omniform-desktop", "install -Dm755 omniform /app/bin/omniform", "install -Dm755 omniform-desktop /app/bin/omniform-desktop")
    for item in required:
        if item not in listing:
            raise SystemExit(f"{fmt} payload is missing {item.strip()}")
    print(f"{fmt} payload contains CLI and GUI")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
