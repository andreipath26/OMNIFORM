"""Keep the advertised provider matrix and qualification runner in sync."""

import json
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
MATRIX = ROOT / "tests" / "provider_matrix.json"
CI = ROOT / ".github" / "workflows" / "ci.yml"
PROVIDERS = ROOT / "docs" / "PROVIDERS.md"


class ProviderMatrixTests(unittest.TestCase):
    def test_provider_matrix_is_well_formed_and_documented(self):
        data = json.loads(MATRIX.read_text())
        required = data["qualification"]["required_tools"]
        self.assertEqual(len(required), len(set(required)))
        for group, tools in data["capabilities"].items():
            self.assertTrue(tools, group)
        ci = CI.read_text()
        ci_markers = {
            "convert": "imagemagick",
            "soffice": "libreoffice",
            "mutool": "mupdf-tools",
            "rsvg-convert": "librsvg2-bin",
            "exiftool": "libimage-exiftool-perl",
            "pdftk": "pdftk-java",
            "tar": "tar",
        }
        for tool in required:
            self.assertIn(ci_markers.get(tool, tool), ci, f"{tool} is absent from the CI dependency set")
        docs = PROVIDERS.read_text()
        for tool in ("ffmpeg", "qpdf", "ocrmypdf", "pdftk", "mutool", "fontforge", "assimp"):
            self.assertIn(f"`{tool}`", docs)

    def test_unqualified_capabilities_are_explicitly_recorded(self):
        data = json.loads(MATRIX.read_text())
        notes = data["explicitly_unqualified"]
        for key in ("rar", "pdfa-validation", "pdf-forms", "hardware-encoding"):
            self.assertTrue(notes[key].strip())

