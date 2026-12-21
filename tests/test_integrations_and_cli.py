"""Smoke tests for OS integration scripts and P01/P04 deliverables."""

from __future__ import annotations

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class IntegrationScriptTests(unittest.TestCase):
    def test_os_integration_scripts_exist(self) -> None:
        for rel in (
            "integrations/linux/omniform-linux-integration.sh",
            "integrations/windows/omniform-windows-integration.ps1",
            "integrations/macos/omniform-macos-integration.sh",
        ):
            self.assertTrue((ROOT / rel).exists(), f"Missing {rel}")

    @unittest.skipUnless(sys.platform.startswith("linux"), "Linux shell integration test requires Linux")
    def test_linux_integration_script_check_render_and_install_in_temp_home(self) -> None:
        script = ROOT / "integrations" / "linux" / "omniform-linux-integration.sh"
        syntax = subprocess.run(
            ["bash", "-n", str(script)],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(syntax.returncode, 0, syntax.stderr)

        with tempfile.TemporaryDirectory() as tmp:
            env = os.environ.copy()
            env["HOME"] = tmp
            env["XDG_DATA_HOME"] = str(Path(tmp) / "xdg-data")
            env["XDG_CONFIG_HOME"] = str(Path(tmp) / "xdg-config")

            check = subprocess.run(
                ["bash", str(script), "--check"],
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(check.returncode, 0, check.stdout + check.stderr)

            render_dir = Path(tmp) / "rendered"
            render = subprocess.run(
                ["bash", str(script), "--render-dir", str(render_dir)],
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(render.returncode, 0, render.stdout + render.stderr)
            self.assertTrue(any(render_dir.iterdir()), "expected rendered integration files")

            install = subprocess.run(
                ["bash", str(script), "--install"],
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(install.returncode, 0, install.stdout + install.stderr)


if __name__ == "__main__":
    unittest.main()
