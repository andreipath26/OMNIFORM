"""Smoke tests for OS integration scripts and P01/P04 deliverables."""

from __future__ import annotations

import os
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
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

    def test_compiled_platform_contract_is_present(self) -> None:
        platform = ROOT / "platform" / "src"
        integration = (platform / "integration.rs").read_text()
        self.assertIn("pub fn install", integration)
        self.assertIn("pub fn uninstall", integration)
        self.assertIn("pub fn notify", integration)
        self.assertIn("IntegrationOptions", integration)
        linux = (platform / "linux.rs").read_text()
        self.assertIn("nautilus/scripts/omniform", linux)
        self.assertIn("kservices6/omniform.desktop", linux)
        self.assertIn("Thunar/uca.xml", linux)
        windows = (platform / "windows.rs").read_text()
        self.assertIn("HKCU", windows)
        self.assertIn("OMNIFORM.lnk", windows)
        macos = (platform / "macos.rs").read_text()
        self.assertIn("Library/Services/OMNIFORM.workflow", macos)
        self.assertIn("document.wflow", macos)

    @unittest.skipUnless(sys.platform.startswith("linux"), "compiled Linux integration test requires Linux")
    def test_linux_compiled_registration_contract_has_managed_marker(self) -> None:
        source = (ROOT / "platform" / "src" / "linux.rs").read_text()
        self.assertGreaterEqual(source.count("X-OMNIFORM-Managed=true"), 4)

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
            rendered = {path.name: path for path in render_dir.iterdir()}
            self.assertEqual(
                set(rendered),
                {
                    "omniform-kde-servicemenu.desktop",
                    "omniform-background.desktop",
                    "omniform-nautilus-script",
                    "omniform-thunar-uca.xml",
                },
            )
            self.assertTrue(all("X-OMNIFORM-Managed=true" in path.read_text() for path in rendered.values()))
            ET.parse(rendered["omniform-thunar-uca.xml"])

            install = subprocess.run(
                ["bash", str(script), "--install"],
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(install.returncode, 0, install.stdout + install.stderr)

            uninstall = subprocess.run(
                ["bash", str(script), "--uninstall"],
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(uninstall.returncode, 0, uninstall.stdout + uninstall.stderr)

            expected = (
                Path(env["XDG_DATA_HOME"]) / "kservices5/omniform-kde-servicemenu.desktop",
                Path(env["XDG_DATA_HOME"]) / "kservices6/omniform-kde-servicemenu.desktop",
                Path(env["XDG_DATA_HOME"]) / "nautilus/scripts/omniform",
                Path(env["XDG_CONFIG_HOME"]) / "Thunar/uca.xml",
                Path(env["XDG_CONFIG_HOME"]) / "autostart/omniform-background.desktop",
            )
            self.assertTrue(all(not path.exists() for path in expected))

    @unittest.skipUnless(sys.platform.startswith("linux"), "portable Linux integration contract requires Linux")
    def test_linux_integration_refuses_unmanaged_files_without_partial_mutation(self) -> None:
        script = ROOT / "integrations/linux/omniform-linux-integration.sh"
        with tempfile.TemporaryDirectory() as tmp:
            env = os.environ.copy()
            env["HOME"] = tmp
            env["XDG_DATA_HOME"] = str(Path(tmp) / "xdg-data")
            env["XDG_CONFIG_HOME"] = str(Path(tmp) / "xdg-config")
            target = Path(env["XDG_CONFIG_HOME"]) / "Thunar/uca.xml"
            target.parent.mkdir(parents=True)
            target.write_text("owned-by-user\n")
            result = subprocess.run(
                ["bash", str(script), "--install"],
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(target.read_text(), "owned-by-user\n")
            self.assertFalse((Path(env["XDG_DATA_HOME"]) / "nautilus/scripts/omniform").exists())

    def test_cross_platform_scripts_and_markers_are_portable_contracts(self) -> None:
        linux = (ROOT / "integrations/linux/omniform-linux-integration.sh").read_text()
        windows = (ROOT / "integrations/windows/omniform-windows-integration.ps1").read_text()
        macos = (ROOT / "integrations/macos/omniform-macos-integration.sh").read_text()
        for source in (linux, windows, macos):
            self.assertIn("install", source)
            self.assertIn("uninstall", source)
            self.assertIn("force", source.lower())
        self.assertIn("kservices5", linux)
        self.assertIn("kservices6", linux)
        self.assertIn("Thunar", linux)
        self.assertIn(".omniform", windows)
        self.assertIn("notify", windows)
        self.assertIn("X-OMNIFORM-Managed", macos)
        self.assertIn("pbs -update", macos)

    def test_cross_platform_rust_adapters_cover_lifecycle_surfaces(self) -> None:
        platform = ROOT / "platform" / "src"
        linux = (platform / "linux.rs").read_text()
        windows = (platform / "windows.rs").read_text()
        macos = (platform / "macos.rs").read_text()
        self.assertIn("kservices5", linux)
        self.assertIn("kservices6", linux)
        self.assertIn("Thunar/uca.xml", linux)
        self.assertIn("EXPLORER_KEY", windows)
        self.assertIn("ASSOCIATION_KEY", windows)
        self.assertIn("ToastNotification", windows)
        self.assertIn("Library/Services/OMNIFORM.workflow", macos)
        self.assertIn("X-OMNIFORM-Managed=true", macos)

    @unittest.skipUnless(sys.platform.startswith("linux"), "bash syntax check requires Linux")
    def test_packaging_scripts_have_valid_bash_syntax(self) -> None:
        for rel in (
            "packaging/scripts/build_deb.sh",
            "packaging/scripts/build_rpm.sh",
            "packaging/scripts/build_appimage.sh",
            "packaging/scripts/build_arch.sh",
            "packaging/scripts/build_dmg.sh",
        ):
            path = ROOT / rel
            self.assertTrue(path.exists(), f"Missing {path}")
            syntax = subprocess.run(
                ["bash", "-n", str(path)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(syntax.returncode, 0, syntax.stderr)

        for rel in (
            "integrations/linux/omniform-linux-integration.sh",
            "integrations/macos/omniform-macos-integration.sh",
        ):
            syntax = subprocess.run(
                ["bash", "-n", str(ROOT / rel)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(syntax.returncode, 0, syntax.stderr)

    def test_powershell_contract_parses_when_runtime_is_available(self) -> None:
        pwsh = next(
            (candidate for candidate in ("pwsh", "powershell") if subprocess.run(
                ["bash", "-lc", f"command -v {candidate} >/dev/null 2>&1"], check=False
            ).returncode == 0),
            None,
        )
        if pwsh is None:
            self.skipTest("PowerShell runtime is unavailable on this host")
        script = ROOT / "integrations/windows/omniform-windows-integration.ps1"
        command = f"[scriptblock]::Create((Get-Content -Raw -LiteralPath '{script}')) | Out-Null"
        result = subprocess.run([pwsh, "-NoProfile", "-NonInteractive", "-Command", command], capture_output=True, text=True, check=False)
        self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == "__main__":
    unittest.main()
