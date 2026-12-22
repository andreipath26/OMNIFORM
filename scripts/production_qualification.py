#!/usr/bin/env python3
"""Run OMNIFORM's end-to-end production qualification sequence."""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def command_available(command: str) -> bool:
    return shutil.which(command) is not None


def run_phase(name: str, command: list[str], report: list[dict], *, required: bool) -> bool:
    started = time.monotonic()
    if not command_available(command[0]):
        report.append({"name": name, "command": command, "status": "missing", "exit_code": None,
                       "duration_seconds": 0.0, "stdout": "",
                       "stderr": f"required executable is unavailable: {command[0]}"})
        return not required
    process = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, check=False)
    report.append({"name": name, "command": command,
                   "status": "passed" if process.returncode == 0 else "failed",
                   "exit_code": process.returncode,
                   "duration_seconds": round(time.monotonic() - started, 3),
                   "stdout": process.stdout, "stderr": process.stderr})
    return process.returncode == 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--strict", action="store_true", help="fail when required toolchains are missing")
    parser.add_argument("--report", type=Path, default=ROOT / "qualification-report.json")
    args = parser.parse_args()
    report: list[dict] = []
    success = True
    python = sys.executable
    phases = [
        ("python-compile", [python, "-m", "compileall", "-q", "tests", "scripts"]),
        ("cargo-format", ["cargo", "fmt", "--all", "--", "--check"]),
        ("cargo-test", ["cargo", "test", "--locked", "--workspace", "--all-targets"]),
        ("cargo-clippy", ["cargo", "clippy", "--locked", "--workspace", "--all-targets", "--", "-D", "warnings"]),
        ("cargo-release-build", ["cargo", "build", "--locked", "--release", "-p", "omniform"]),
    ]
    if not os.environ.get("OMNIFORM_QUALIFICATION_NESTED"):
        phases.insert(0, ("python-contracts", [python, "-m", "unittest", "discover", "-s", "tests", "-p", "*.py"]))
    else:
        report.append({"name": "python-contracts", "status": "skipped", "reason": "nested qualification invocation"})
    for name, command in phases:
        success = run_phase(name, command, report, required=args.strict) and success

    desktop_build = ROOT / "target" / "qualification-desktop"
    if command_available("cmake"):
        for name, command in (
            ("desktop-configure", ["cmake", "-S", "desktop", "-B", str(desktop_build), "-DCMAKE_BUILD_TYPE=Release"]),
            ("desktop-build", ["cmake", "--build", str(desktop_build), "--config", "Release", "--parallel"]),
            ("desktop-tests", ["ctest", "--test-dir", str(desktop_build), "-C", "Release", "--output-on-failure"]),
        ):
            success = run_phase(name, command, report, required=args.strict) and success
    else:
        success = run_phase("desktop-toolchain", ["cmake"], report, required=args.strict) and success

    success = run_phase("release-metadata", [python, "packaging/scripts/validate_release.py"], report, required=True) and success
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps({"strict": args.strict, "success": success, "phases": report}, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"success": success, "report": str(args.report), "phases": len(report)}))
    return 0 if success else 1


if __name__ == "__main__":
    raise SystemExit(main())
