import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


class ReleaseQualificationTests(unittest.TestCase):
    def test_release_workflow_is_fail_closed(self):
        workflow = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
        self.assertIn("needs: [sbom, desktop-packaging-contract, linux, arch, windows, macos]", workflow)
        self.assertIn("merge-multiple: false", workflow)
        self.assertIn("omniform.cdx.json", workflow)
        self.assertIn("verify-checksums.sh", workflow)
        self.assertIn("verify-signatures.sh --required", workflow)
        for suffix in ("*.deb", "*.rpm", "*.AppImage", "*.flatpak", "*.pkg.tar.*", "*.msi", "*.dmg", "*.pkg"):
            self.assertIn(suffix, workflow)

    @unittest.skipUnless(sys.platform.startswith("linux"), "checksum shell contract requires GNU Bash on Linux")
    def test_manifest_and_checksum_contract(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            artifact = directory / "OMNIFORM-test.deb"
            artifact.write_bytes(b"test installer")
            subprocess.run(
                [sys.executable, "packaging/scripts/create_artifact_manifest.py", "--artifact-dir", temp,
                 "--platform", "linux", "--format", "deb", "--version", "0.1.0", "--source-revision", "test"],
                cwd=ROOT, check=True,
            )
            subprocess.run(["bash", "packaging/scripts/checksums.sh", temp], cwd=ROOT, check=True)
            subprocess.run(["bash", "packaging/scripts/verify-checksums.sh", temp], cwd=ROOT, check=True)
            manifest = json.loads((directory / "build-manifest.json").read_text(encoding="utf-8"))
            self.assertTrue(manifest["installers_built"])
            self.assertEqual(manifest["source_revision"], "test")
            self.assertEqual(manifest["artifacts"][0]["name"], artifact.name)

    def test_fuzz_targets_are_declared(self):
        cargo = (ROOT / "fuzz/Cargo.toml").read_text(encoding="utf-8")
        self.assertIn('name = "fuzz_archive_and_inspect"', cargo)
        self.assertIn('name = "fuzz_text_transforms"', cargo)


if __name__ == "__main__":
    unittest.main()
