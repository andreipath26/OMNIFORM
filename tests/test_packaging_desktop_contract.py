#!/usr/bin/env python3
"""Guard the release surface against publishing CLI-only desktop packages."""

from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[1]


class DesktopPackagingContract(unittest.TestCase):
    def test_desktop_entries_launch_the_gui(self) -> None:
        entries = (
            ROOT / "packaging/deb/omniform.desktop",
            ROOT / "packaging/appimage/omniform.desktop",
            ROOT / "packaging/flatpak/org.omniform.OMNIFORM.desktop",
        )
        for entry in entries:
            with self.subTest(entry=entry):
                text = entry.read_text(encoding="utf-8")
                self.assertIn("Exec=omniform-desktop %U", text, entry)
                self.assertNotIn("Exec=omniform %U", text, entry)

    def test_release_workflow_builds_desktop_before_packaging(self) -> None:
        workflow = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
        self.assertIn("omniform-desktop", workflow)
        self.assertIn("cmake --build", workflow)

    def test_non_deb_builders_declare_desktop_input(self) -> None:
        scripts = (
            ROOT / "packaging/scripts/build_appimage.sh",
            ROOT / "packaging/scripts/build_flatpak.sh",
            ROOT / "packaging/scripts/build_arch.sh",
            ROOT / "packaging/scripts/build_dmg.sh",
            ROOT / "packaging/scripts/build_pkg.sh",
        )
        for script in scripts:
            with self.subTest(script=script):
                self.assertIn("--desktop", script.read_text(encoding="utf-8"), script)

    def test_appimage_launcher_starts_the_gui(self) -> None:
        launcher = (ROOT / "packaging/appimage/AppRun.in").read_text(encoding="utf-8")
        self.assertIn("omniform-desktop", launcher)


if __name__ == "__main__":
    unittest.main()
